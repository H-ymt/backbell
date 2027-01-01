import { icon } from "./icons";
import { invokeCommand } from "./ipc";
import { linkify } from "./linkify";
import { formatAbsoluteTime } from "./time";
import type { NotificationItem } from "./types";

export const notificationModalHtml = `
  <dialog class="modal" id="notification-modal" aria-labelledby="modal-title">
    <div class="modal-nav">
      <button type="button" class="secondary icon-btn" id="modal-previous" aria-label="前のお知らせ">${icon("chevron-left", 16)}</button>
      <button type="button" class="secondary icon-btn" id="modal-next" aria-label="次のお知らせ">${icon("chevron-right", 16)}</button>
      <span class="modal-position" id="modal-position"></span>
      <button type="button" class="secondary icon-btn" id="modal-close" aria-label="閉じる">${icon("x", 16)}</button>
    </div>
    <div class="modal-head" aria-live="polite">
      <div class="item-meta">
        <span class="item-key" id="modal-key"></span>
        <span class="item-reason" id="modal-reason"></span>
      </div>
      <h1 class="modal-title" id="modal-title"></h1>
      <p class="modal-byline"><span class="item-sender" id="modal-sender"></span><time id="modal-time"></time></p>
    </div>
    <div class="modal-body" id="modal-body" role="region" aria-label="本文" tabindex="0" autofocus></div>
    <p class="error-text modal-error" id="modal-error" role="alert"></p>
    <div class="modal-actions">
      <button type="button" class="secondary" id="modal-open">Backlogで開く</button>
      <button type="button" id="modal-read">既読にして次へ</button>
    </div>
  </dialog>`;

export interface NotificationModal {
  readonly isOpen: boolean;
  /** 前後の順番は、このとき渡した一覧で固定する。 */
  open(items: readonly NotificationItem[], index: number): void;
  move(step: 1 | -1): void;
  close(): void;
}

function byId<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) {
    throw new Error(`missing element #${id}`);
  }
  return node as T;
}

/** `onClose` には、開いたときの一覧と、最初に開いたお知らせの id を渡す。 */
export function setupNotificationModal(
  onClose: (items: readonly NotificationItem[], openedId: number) => void,
): NotificationModal {
  const dialog = byId<HTMLDialogElement>("notification-modal");
  const body = byId("modal-body");
  const error = byId("modal-error");

  let items: readonly NotificationItem[] = [];
  let openedId = 0;
  let index = 0;
  /** 送信中に移動したり押し直したりすると、読んでいないお知らせまで既読になりうる。 */
  let sending = false;
  /** 開くたびに増やす。閉じる前に送った要求の応答を、開き直した後の画面に反映しない。 */
  let session = 0;

  function syncButtons(): void {
    // disabled にするとフォーカスが外れ、キーボードで続けて操作できなくなる。
    const setUnavailable = (id: string, unavailable: boolean): void =>
      byId(id).setAttribute("aria-disabled", String(unavailable));
    setUnavailable("modal-previous", sending || index === 0);
    setUnavailable("modal-next", sending || index >= items.length - 1);
    setUnavailable("modal-open", sending);
    setUnavailable("modal-read", sending);
  }

  function show(next: number): void {
    const item = items[next];
    if (!item) {
      return;
    }
    index = next;
    byId("modal-position").textContent = `${index + 1} / ${items.length}`;
    byId("modal-key").textContent = item.key ?? "";
    byId("modal-key").hidden = !item.key;
    byId("modal-reason").textContent = item.reasonLabel;
    byId("modal-title").textContent = item.summary;
    const sender = item.senderName?.trim() ?? "";
    byId("modal-sender").textContent = sender;
    byId("modal-sender").hidden = !sender;
    const time = byId<HTMLTimeElement>("modal-time");
    time.textContent = formatAbsoluteTime(item.created) ?? "";
    time.dateTime = item.created ?? "";
    const text = item.body?.trim() ?? "";
    // 本文のリンクにフォーカスがあると、入れ替えたときにフォーカスを失う。
    if (body.contains(document.activeElement)) {
      body.focus();
    }
    body.classList.toggle("empty", !text);
    body.replaceChildren(text ? linkify(text) : "本文はありません。");
    body.scrollTop = 0;
    error.textContent = "";
    syncButtons();
  }

  function move(step: 1 | -1): void {
    if (!sending) {
      show(index + step);
    }
  }

  async function send(command: "open_notification" | "mark_notification_read"): Promise<boolean> {
    if (sending) {
      return false;
    }
    const sentIn = session;
    sending = true;
    error.textContent = "";
    syncButtons();
    const failure = await invokeCommand(command, { item: items[index] }).then(
      () => null,
      (err: unknown) => String(err),
    );
    if (sentIn !== session) {
      return false;
    }
    sending = false;
    error.textContent = failure ?? "";
    syncButtons();
    return failure === null;
  }

  async function readAndAdvance(): Promise<void> {
    if (!(await send("mark_notification_read")) || !dialog.open) {
      return;
    }
    if (index < items.length - 1) {
      show(index + 1);
    } else {
      dialog.close();
    }
  }

  byId("modal-previous").addEventListener("click", () => move(-1));
  byId("modal-next").addEventListener("click", () => move(1));
  byId("modal-close").addEventListener("click", () => dialog.close());
  byId("modal-open").addEventListener("click", () => void send("open_notification"));
  byId("modal-read").addEventListener("click", (event) => {
    // ダブルクリックの 2 回目は、次に出たお知らせを読む前に既読にしてしまう。
    if (event.detail <= 1) {
      void readAndAdvance();
    }
  });
  dialog.addEventListener("keydown", (event) => {
    // Enter を押し続けると、読む前のお知らせまで続けて既読になる。
    if (event.key === "Enter" && event.repeat) {
      event.preventDefault();
    }
  });
  const followLink = (event: MouseEvent): void => {
    const link = event.target instanceof Element ? event.target.closest("a") : null;
    if (!link) {
      return;
    }
    // 既定の動作では、アプリの画面そのものがリンク先に変わる。
    event.preventDefault();
    void invokeCommand("open_link", { url: link.href }).catch((err: unknown) => {
      error.textContent = String(err);
    });
  };
  body.addEventListener("click", followLink);
  body.addEventListener("auxclick", followLink);
  // WebKit は Esc の keydown をページに渡す前に閉じるので、ウィンドウを隠す Esc と区別できなくなる。
  // ここでは閉じず、main.ts の keydown で閉じる。
  dialog.addEventListener("cancel", (event) => event.preventDefault());
  dialog.addEventListener("close", () => onClose(items, openedId));

  return {
    get isOpen() {
      return dialog.open;
    },
    open(nextItems, nextIndex) {
      const item = nextItems[nextIndex];
      if (!item || dialog.open) {
        return;
      }
      session += 1;
      sending = false;
      items = nextItems;
      openedId = item.id;
      dialog.showModal();
      show(nextIndex);
    },
    move,
    close: () => dialog.close(),
  };
}
