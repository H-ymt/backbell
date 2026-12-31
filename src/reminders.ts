import { invoke } from "@tauri-apps/api/core";
import { icon } from "./icons";
import { formatReminderTime } from "./time";
import type { NotificationItem, Reminder, RemindWhen } from "./types";

const TOAST_MS = 10_000;
const CHOICES: readonly { when: RemindWhen; label: string }[] = [
  { when: "inOneHour", label: "1時間後" },
  { when: "tomorrowMorning", label: "明日の朝（9:00）" },
];

/** 一覧は確認のたびに描き直すので、開いている間に消えないよう一覧の外に置く。 */
export const remindersHtml = `
  <div class="snooze-menu reminder-menu" id="reminder-menu" role="menu" aria-label="あとで知らせる" hidden>${CHOICES.map(
    ({ when, label }) =>
      `<button type="button" class="snooze-option" role="menuitem" data-when="${when}">${label}</button>`,
  ).join("")}</div>
  <div class="toast" id="toast">
    <p id="toast-message" role="status"></p>
    <button type="button" class="secondary compact-btn" id="toast-undo" hidden>元に戻す</button>
  </div>`;

export interface ReminderControls {
  readonly isMenuOpen: boolean;
  /** 予約がなければ「あとで知らせる」、あれば取り消しを兼ねた時刻を行に加える。 */
  addTo(row: HTMLElement, item: NotificationItem): void;
  update(reminders: readonly Reminder[]): void;
  refreshLabels(): void;
  /** 一覧を描き直した後に、開いているメニューを行の新しい位置へ合わせる。行がなければ閉じる。 */
  followRow(): void;
  closeMenu(): void;
  handleMenuKey(event: KeyboardEvent): void;
}

function byId<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) {
    throw new Error(`missing element #${id}`);
  }
  return node as T;
}

/** `focusRow` は、メニューを閉じた後に元の行へフォーカスを戻す。 */
export function setupReminders(focusRow: (id: number) => void): ReminderControls {
  const menu = byId("reminder-menu");
  const toast = byId("toast");
  const message = byId("toast-message");
  const undo = byId("toast-undo");
  const options = Array.from(menu.querySelectorAll<HTMLButtonElement>("button"));

  let remindAt = new Map<number, number>();
  let menuFor: number | null = null;
  let undoFor: number | null = null;
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  function hideToast(): void {
    clearTimeout(toastTimer);
    toast.classList.remove("shown");
    message.textContent = "";
    undo.hidden = true;
    undoFor = null;
  }

  function showToast(text: string, undoId: number | null): void {
    clearTimeout(toastTimer);
    toast.classList.add("shown");
    message.textContent = text;
    undo.hidden = undoId === null;
    undoFor = undoId;
    const expire = (): void => {
      // 押そうとしている間に消さない。
      if (toast.matches(":hover, :focus-within")) {
        toastTimer = setTimeout(expire, TOAST_MS);
      } else {
        hideToast();
      }
    };
    toastTimer = setTimeout(expire, TOAST_MS);
  }

  function closeMenu(): void {
    if (menuFor === null) {
      return;
    }
    const id = menuFor;
    menuFor = null;
    const hadFocus = menu.contains(document.activeElement);
    menu.hidden = true;
    document
      .querySelector('.item-remind[aria-expanded="true"]')
      ?.setAttribute("aria-expanded", "false");
    if (hadFocus) {
      focusRow(id);
    }
  }

  function placeMenu(button: HTMLElement): void {
    const anchor = button.getBoundingClientRect();
    const below = anchor.bottom + 4;
    const fitsBelow = below + menu.offsetHeight <= window.innerHeight - 8;
    menu.style.top = `${fitsBelow ? below : anchor.top - 4 - menu.offsetHeight}px`;
    menu.style.left = `${Math.max(8, anchor.right - menu.offsetWidth)}px`;
  }

  function openMenu(button: HTMLElement, id: number): void {
    closeMenu();
    menuFor = id;
    button.setAttribute("aria-expanded", "true");
    menu.hidden = false;
    placeMenu(button);
    options[0]?.focus();
  }

  async function reserve(id: number, when: RemindWhen): Promise<void> {
    try {
      const at = await invoke<number>("remind_later", { id, when });
      showToast(`${formatReminderTime(at)} に通知します`, id);
    } catch (err) {
      showToast(`予約できませんでした: ${String(err)}`, null);
    }
  }

  async function cancel(id: number): Promise<void> {
    hideToast();
    try {
      await invoke("cancel_reminder", { id });
    } catch (err) {
      showToast(`取り消せませんでした: ${String(err)}`, null);
    }
  }

  function setLabel(button: HTMLElement, at: number): void {
    const time = formatReminderTime(at);
    const label = button.querySelector("span");
    if (label) {
      label.textContent = time;
    }
    button.title = "再通知を取り消す";
    button.setAttribute("aria-label", `${time} の再通知を取り消す`);
  }

  for (const option of options) {
    option.addEventListener("click", () => {
      const id = menuFor;
      const choice = CHOICES.find(({ when }) => when === option.dataset.when);
      closeMenu();
      if (id !== null && choice) {
        void reserve(id, choice.when);
      }
    });
  }
  undo.addEventListener("click", () => {
    if (undoFor !== null) {
      const id = undoFor;
      void cancel(id);
      focusRow(id);
    }
  });
  document.addEventListener("pointerdown", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    if (!target?.closest("#reminder-menu, .item-remind")) {
      closeMenu();
    }
  });
  // メニューは画面に固定した位置に出すので、一覧が動くと行からずれる。
  document.addEventListener("scroll", closeMenu, true);
  window.addEventListener("resize", closeMenu);

  return {
    get isMenuOpen() {
      return menuFor !== null;
    },
    addTo(row, item) {
      const at = remindAt.get(item.id);
      const button = document.createElement("button");
      button.type = "button";
      if (at === undefined) {
        button.className = "item-action item-remind";
        button.title = "あとで知らせる";
        button.setAttribute("aria-label", `${item.key ?? item.summary} をあとで知らせる`);
        button.setAttribute("aria-haspopup", "menu");
        button.setAttribute("aria-expanded", String(menuFor === item.id));
        button.innerHTML = icon("clock", 16);
        button.addEventListener("click", () => {
          if (menuFor === item.id) {
            closeMenu();
          } else {
            openMenu(button, item.id);
          }
        });
      } else {
        row.classList.add("reserved");
        button.className = "secondary item-reminder";
        button.dataset.remindAt = String(at);
        button.innerHTML = `${icon("clock", 12)}<span></span>${icon("x", 12)}`;
        setLabel(button, at);
        button.addEventListener("click", () => void cancel(item.id));
      }
      row.append(button);
    },
    update(reminders) {
      remindAt = new Map(reminders.map(({ id, at }) => [id, at]));
      if (undoFor !== null && !remindAt.has(undoFor)) {
        hideToast();
      }
    },
    refreshLabels() {
      for (const button of document.querySelectorAll<HTMLElement>(".item-reminder")) {
        setLabel(button, Number(button.dataset.remindAt));
      }
    },
    followRow() {
      const button = document.querySelector<HTMLElement>('.item-remind[aria-expanded="true"]');
      if (button) {
        placeMenu(button);
      } else {
        closeMenu();
      }
    },
    closeMenu,
    handleMenuKey(event) {
      const index = options.indexOf(document.activeElement as HTMLButtonElement);
      if (event.key === "Escape" || event.key === "Tab") {
        event.preventDefault();
        closeMenu();
      } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const step = event.key === "ArrowDown" ? 1 : -1;
        options[(index + step + options.length) % options.length]?.focus();
      }
    },
  };
}
