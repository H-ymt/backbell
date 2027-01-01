import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { appearanceScene, type Scheme } from "./appearance-scene";
import { icon } from "./icons";
import { invokeCommand, type CommandMap } from "./ipc";
import {
  notificationModalHtml,
  setupNotificationModal,
  type NotificationModal,
} from "./notification-modal";
import { remindersHtml, setupReminders, type ReminderControls } from "./reminders";
import "./styles.css";
import { formatAbsoluteTime, formatRelativeTime } from "./time";
import type { Appearance, AppStatus, NotificationItem, PublicSettings } from "./types";

const UPDATE_CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;
const RELATIVE_TIME_TICK_MS = 60 * 1000;
/** 見えるのは 2 行だけだが、スクリーンリーダーは行の文字をすべて読むので、2 行に足りる長さで切る。 */
const MAX_ROW_BODY_CHARS = 300;
const INTERVAL_PRESETS = [
  { label: "10秒", secs: 10 },
  { label: "30秒", secs: 30 },
  { label: "1分", secs: 60 },
  { label: "3分", secs: 180 },
  { label: "5分", secs: 300 },
] as const;

const APPEARANCES: readonly { value: Appearance; label: string; schemes: readonly Scheme[] }[] = [
  { value: "system", label: "システム", schemes: ["light", "dark"] },
  { value: "light", label: "ライト", schemes: ["light"] },
  { value: "dark", label: "ダーク", schemes: ["dark"] },
];

type TabId = "inbox" | "settings";

const SETTING_FIELDS = ["host", "api-key", "interval"] as const;
type SettingField = (typeof SETTING_FIELDS)[number];

let currentTab: TabId = "inbox";
/** 各欄に最後に表示した保存済みの値。欄の値がこれと違えば未保存の入力なので、画面の更新で上書きしない。 */
const shownValues: Record<SettingField, string> = { host: "", "api-key": "", interval: "10" };
/** 保存中の値。1 回の確定で Enter と blur などが重なっても、二重に保存しない。 */
const savingValues = new Map<SettingField, string>();
let currentNotifications: NotificationItem[] = [];
let currentStatus: AppStatus | null = null;
let modal: NotificationModal;
let reminders: ReminderControls;
let latestRefresh = 0;

function el<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) {
    throw new Error(`missing element #${id}`);
  }
  return node as T;
}

function renderShell(): void {
  const root = document.getElementById("app");
  if (!root) {
    return;
  }
  const presetButtons = INTERVAL_PRESETS.map(
    (preset) =>
      `<button type="button" class="preset-btn secondary" data-interval-secs="${preset.secs}">${preset.label}</button>`,
  ).join("");
  const appearanceOptions = APPEARANCES.map(
    ({ value, label, schemes }) => `
      <label class="appearance-option">
        <input type="radio" name="appearance" value="${value}" />
        <span class="appearance-preview">${schemes.map(appearanceScene).join("")}</span>
        <span>${label}</span>
      </label>`,
  ).join("");

  root.innerHTML = `
    <div class="shell">
      <aside class="sidebar">
        <div class="sidebar-brand" data-tauri-drag-region>
          <h1>Backbell</h1>
          <p>Backlog 非公式</p>
        </div>
        <nav class="nav" aria-label="表示切替">
          <button type="button" class="nav-item active" id="tab-inbox" aria-current="page">
            ${icon("bell", 16)}
            <span class="nav-label">お知らせ</span>
            <span class="nav-badge" id="unread-badge" hidden></span>
          </button>
          <button type="button" class="nav-item" id="tab-settings">
            ${icon("sliders-2-horizontal", 16)}
            <span class="nav-label">設定</span>
          </button>
        </nav>
        <div class="monitor">
          <span class="monitor-dot" id="monitor-dot"></span>
          <div>
            <p class="monitor-label" id="status-badge" role="status">待機中</p>
            <small id="status-meta"></small>
          </div>
        </div>
      </aside>

      <div class="main" id="main">
        <header class="topbar" data-tauri-drag-region>
          <h2 id="page-title">お知らせ</h2>
          <div class="quick-actions" id="quick-actions">
            <button type="button" id="check-now">今すぐ確認</button>
            <div class="pause-group">
              <button type="button" class="secondary" id="toggle-pause">一時停止</button>
              <button type="button" class="secondary snooze-trigger" id="snooze-trigger" title="時間指定で一時停止" aria-label="時間指定で一時停止" aria-haspopup="menu" aria-expanded="false">${icon("chevron-down", 12)}</button>
              <div class="snooze-menu" id="snooze-menu" role="menu" hidden>
                <button type="button" class="snooze-option" role="menuitem" data-snooze-minutes="30">30分</button>
                <button type="button" class="snooze-option" role="menuitem" data-snooze-minutes="60">1時間</button>
              </div>
            </div>
          </div>
        </header>

        <div class="update-banner" id="update-banner" hidden>
          <p id="update-message" role="status"></p>
          <button type="button" class="secondary" id="install-update">更新して再起動</button>
        </div>

        <div class="status-bar">
          <p class="status-line" id="status-message">読み込み中…</p>
          <button type="button" class="secondary compact-btn" id="status-settings-action" hidden>設定を開く</button>
        </div>
        <p class="error-text" id="error-message" role="alert"></p>
        <p class="error-text" id="open-error" role="alert"></p>

        <section class="panel" id="panel-inbox" aria-labelledby="page-title">
          <p class="empty" id="notifications-empty" hidden>未読お知らせはありません。</p>
          <div class="connect-prompt" id="connect-prompt" hidden>
            <p>接続すると、自分宛ての未読お知らせがここに並びます。</p>
            <button type="button" id="open-settings">接続を設定</button>
          </div>
          <ul class="notifications" id="notifications-list" aria-label="未読お知らせ"></ul>
        </section>

        <section class="panel" id="panel-settings" aria-labelledby="page-title" hidden>
          <h3>接続</h3>
          <div class="group-card">
            <div class="setting-row">
              <div>
                <label for="host">Backlog スペースホスト</label>
                <p class="result error-text" id="host-result" role="status"></p>
              </div>
              <input id="host" name="host" type="text" autocomplete="off" placeholder="example.backlog.jp" required />
            </div>
            <div class="setting-row">
              <div>
                <div class="label-stack">
                  <label for="api-key">Backlog API キー</label>
                  <button type="button" class="link-btn" id="open-api-key-page">Backlog で API キーを発行${icon("arrow-up-right", 12)}</button>
                </div>
                <p class="result error-text" id="api-key-result" role="status"></p>
              </div>
              <input id="api-key" name="apiKey" type="password" autocomplete="off" placeholder="未設定" />
            </div>
            <div class="setting-row">
              <p class="result" id="connection-result" role="status"></p>
              <button type="button" class="secondary" id="test-connection">接続テスト</button>
            </div>
          </div>

          <h3>自動確認</h3>
          <div class="group-card">
            <div class="setting-row">
              <div>
                <div class="label-stack">
                  <label for="interval">確認間隔（秒）</label>
                  <div class="interval-presets" id="interval-presets">${presetButtons}</div>
                </div>
                <p class="result error-text" id="interval-result" role="status"></p>
              </div>
              <input id="interval" name="interval" type="number" min="10" step="1" value="10" />
            </div>
          </div>

          <h3 id="appearance-title">外観</h3>
          <div class="appearance-options" role="radiogroup" aria-labelledby="appearance-title">${appearanceOptions}</div>
          <p class="result" id="appearance-result" role="status"></p>

          <h3>通知と起動</h3>
          <div class="group-card">
            <div class="setting-row">
              <div>
                <label for="notify-assigned-toggle">担当者になったときに通知</label>
                <p class="result" id="notify-assigned-note">オフにしても未読一覧には表示します。コメントが付いているときは通知します。</p>
                <p class="result error-text" id="notify-assigned-result" role="status"></p>
              </div>
              <label class="toggle-control">
                <input type="checkbox" id="notify-assigned-toggle" aria-describedby="notify-assigned-note" />
                <span class="toggle-track" aria-hidden="true"></span>
              </label>
            </div>
            <div class="setting-row">
              <div>
                <label for="autostart-toggle">OS ログイン時に自動起動</label>
                <p class="result" id="autostart-result" role="status"></p>
              </div>
              <label class="toggle-control">
                <input type="checkbox" id="autostart-toggle" />
                <span class="toggle-track" aria-hidden="true"></span>
              </label>
            </div>
            <div class="setting-row">
              <div>
                <p class="setting-title">OS 通知のテスト</p>
                <p class="result" id="test-notification-result" role="status"></p>
              </div>
              <button type="button" class="secondary" id="send-test-notification">テスト通知を送る</button>
            </div>
          </div>

          <h3>更新</h3>
          <div class="group-card">
            <div class="setting-row">
              <div>
                <p id="current-version"></p>
                <p class="result" id="update-result" role="status"></p>
              </div>
              <button type="button" class="secondary" id="check-update">更新を確認</button>
            </div>
          </div>
        </section>
      </div>
    </div>
    ${remindersHtml}
    ${notificationModalHtml}
  `;
}

function updateSettingsAction(): void {
  el("status-settings-action").hidden =
    currentTab !== "inbox" || currentStatus?.kind !== "auth_error";
}

function setTab(tab: TabId): void {
  commitFocusedField();
  currentTab = tab;
  closeSnoozeMenu();
  reminders.closeMenu();
  const inbox = tab === "inbox";
  if (!inbox) {
    modal.close();
  }
  el("tab-inbox").setAttribute("aria-current", inbox ? "page" : "false");
  el("tab-settings").setAttribute("aria-current", inbox ? "false" : "page");
  el("tab-inbox").classList.toggle("active", inbox);
  el("tab-settings").classList.toggle("active", !inbox);
  el("quick-actions").hidden = !inbox;
  el("panel-inbox").hidden = !inbox;
  el("panel-settings").hidden = inbox;
  el("page-title").textContent = inbox ? "お知らせ" : "設定";
  updateSettingsAction();
  el("main").scrollTop = 0;
}

function monitorLabel(status: AppStatus): string {
  if (status.paused) {
    return "一時停止中";
  }
  switch (status.kind) {
    case "ok":
      return "自動確認はオン";
    case "polling":
      return "確認中";
    case "idle":
      return "待機中";
    case "missing_key":
      return "未設定";
    default:
      return "エラー";
  }
}

function setError(message: string): void {
  el("error-message").textContent = message;
  if (message) {
    el("main").scrollTop = 0;
  }
}

function showOpenError(message: string): void {
  const node = el("open-error");
  // 画面の更新のたびに同じ文言を入れ直すと、スクリーンリーダーが繰り返し読み上げる。
  if (node.textContent === message) {
    return;
  }
  node.textContent = message;
  if (message) {
    el("main").scrollTop = 0;
  }
}

function closeSnoozeMenu(): void {
  const menu = el("snooze-menu");
  if (!menu.hidden) {
    menu.hidden = true;
    el("snooze-trigger").setAttribute("aria-expanded", "false");
  }
}

function toggleSnoozeMenu(): void {
  const menu = el("snooze-menu");
  const nextHidden = !menu.hidden;
  menu.hidden = nextHidden;
  el("snooze-trigger").setAttribute("aria-expanded", String(!nextHidden));
}

function syncIntervalPresetButtons(): void {
  const current = Number(el<HTMLInputElement>("interval").value);
  const buttons = document.querySelectorAll<HTMLButtonElement>(".preset-btn");
  for (const btn of buttons) {
    const secs = Number(btn.dataset.intervalSecs);
    btn.classList.toggle("active", secs === current);
  }
}

function applyStatus(status: AppStatus): void {
  currentStatus = status;
  el("status-message").textContent = status.message;
  if (status.paused && status.pausedUntil) {
    el("status-meta").textContent = `${status.pausedUntil} に再開`;
  } else {
    el("status-meta").textContent = status.lastCheckedAt ? `最終確認: ${status.lastCheckedAt}` : "";
  }

  const badge = el("status-badge");
  badge.textContent = monitorLabel(status);
  badge.className = `monitor-label ${status.paused ? "paused" : status.kind}`;
  el("monitor-dot").className = `monitor-dot ${status.paused ? "paused" : status.kind}`;

  const unreadBadge = el("unread-badge");
  if (status.unreadCount > 0) {
    unreadBadge.textContent = String(status.unreadCount);
    unreadBadge.hidden = false;
  } else {
    unreadBadge.textContent = "";
    unreadBadge.hidden = true;
  }

  el("toggle-pause").textContent = status.paused ? "再開" : "一時停止";
  el("snooze-trigger").hidden = status.paused;
  if (status.paused) {
    closeSnoozeMenu();
  }

  updateSettingsAction();
}

function showSavedValue(id: SettingField, value: string): void {
  const input = el<HTMLInputElement>(id);
  if (input.value === shownValues[id]) {
    input.value = value;
    shownValues[id] = value;
  }
}

function applySettings(settings: PublicSettings): void {
  el<HTMLInputElement>("interval").min = String(settings.minPollIntervalSecs);
  el<HTMLInputElement>("api-key").placeholder = settings.apiKeySet
    ? "保存済み（変更する場合のみ入力）"
    : "未設定";
  showSavedValue("host", settings.host);
  showSavedValue("api-key", "");
  showSavedValue("interval", String(settings.pollIntervalSecs));
  syncIntervalPresetButtons();
  el<HTMLInputElement>("notify-assigned-toggle").checked = settings.notifyAssigned;
}

function refreshRelativeTimes(): void {
  const nodes = document.querySelectorAll<HTMLTimeElement>("ul.notifications time.item-time");
  for (const node of nodes) {
    const raw = node.getAttribute("datetime");
    const rel = formatRelativeTime(raw);
    if (rel) {
      node.textContent = rel;
    }
  }
  reminders.refreshLabels();
}

function applyEmptyState(
  items: NotificationItem[],
  settings: PublicSettings,
  status: AppStatus,
): void {
  const empty = items.length === 0;
  const checked =
    status.lastCheckedAt !== null &&
    status.kind !== "missing_key" &&
    monitorLabel(status) !== "エラー";
  el("check-now").classList.toggle("secondary", !settings.apiKeySet);
  el("connect-prompt").hidden = !empty || settings.apiKeySet;
  el("notifications-empty").hidden = !empty || !settings.apiKeySet || !checked;
}

function notificationIdOf(node: Element | null): number | null {
  const row = node?.closest<HTMLElement>("ul.notifications > li");
  return row ? Number(row.dataset.notificationId) : null;
}

/** `items` で `openedId` だった行にフォーカスする。消えていれば次の行、次もなければ前の行に移す。 */
function focusNotification(items: readonly NotificationItem[], openedId: number): void {
  const index = items.findIndex((item) => item.id === openedId);
  const candidates = [...items.slice(index), ...items.slice(0, index).reverse()];
  const shownIds = new Set(currentNotifications.map((item) => item.id));
  const target = candidates.find((item) => shownIds.has(item.id));
  const node = target
    ? document.querySelector<HTMLElement>(
        `ul.notifications > li[data-notification-id="${target.id}"] .item-main`,
      )
    : el("check-now");
  node?.focus();
}

function renderNotifications(items: NotificationItem[]): void {
  const previous = currentNotifications;
  const focusedId = notificationIdOf(document.activeElement);
  currentNotifications = items;
  const list = el<HTMLUListElement>("notifications-list");
  list.innerHTML = "";
  for (const [index, item] of items.entries()) {
    const li = document.createElement("li");
    li.dataset.notificationId = String(item.id);
    const button = document.createElement("button");
    button.type = "button";
    button.className = "item-main";
    button.innerHTML = `
      <div class="item-meta">
        <span class="item-key"></span>
        <span class="item-reason"></span>
        <time class="item-time"></time>
      </div>
      <div class="item-title"></div>
      <div class="item-body"></div>
    `;
    const keyEl = button.querySelector<HTMLElement>(".item-key");
    const reasonEl = button.querySelector<HTMLElement>(".item-reason");
    const titleEl = button.querySelector<HTMLElement>(".item-title");
    const bodyEl = button.querySelector<HTMLElement>(".item-body");
    const timeEl = button.querySelector<HTMLTimeElement>(".item-time");

    if (keyEl) {
      keyEl.textContent = item.key ?? "";
      keyEl.hidden = !item.key;
    }
    if (reasonEl) {
      reasonEl.textContent = item.reasonLabel;
    }
    if (titleEl) {
      titleEl.textContent = item.summary;
    }
    if (bodyEl) {
      const trimmedBody = item.body?.trim().slice(0, MAX_ROW_BODY_CHARS) ?? "";
      const sender = item.senderName?.trim() ?? "";
      if (sender && trimmedBody) {
        const senderSpan = document.createElement("span");
        senderSpan.className = "item-sender";
        senderSpan.textContent = `${sender}: `;
        bodyEl.appendChild(senderSpan);
        bodyEl.appendChild(document.createTextNode(trimmedBody));
        bodyEl.hidden = false;
      } else if (trimmedBody) {
        bodyEl.textContent = trimmedBody;
        bodyEl.hidden = false;
      } else if (sender) {
        bodyEl.textContent = `${sender} からのお知らせ`;
        bodyEl.hidden = false;
      } else {
        bodyEl.hidden = true;
      }
    }
    if (timeEl) {
      const rel = formatRelativeTime(item.created);
      const abs = formatAbsoluteTime(item.created);
      timeEl.textContent = rel ?? "";
      timeEl.setAttribute("datetime", item.created ?? "");
      if (abs) {
        timeEl.title = abs;
      }
    }
    button.addEventListener("click", () => modal.open(items, index));

    const openButton = document.createElement("button");
    openButton.type = "button";
    openButton.className = "item-action";
    openButton.title = "Backlogで開く";
    openButton.setAttribute("aria-label", `${item.key ?? item.summary} をBacklogで開く`);
    openButton.innerHTML = icon("arrow-up-right", 16);
    openButton.addEventListener("click", (event) => {
      // ダブルクリックの 2 回目は、1 件目が消えて繰り上がった別のお知らせに当たり、既読にしてしまう。
      if (event.detail > 1) {
        return;
      }
      void invokeCommand("open_notification", { item }).catch(() => {
        // 失敗は Rust 側が open-error に残す。スペースが変わっていた場合は、一覧を取り直せば行が消える。
        void refresh();
      });
    });
    li.append(button);
    reminders.addTo(li, item);
    li.append(openButton);
    list.appendChild(li);
  }
  if (focusedId !== null) {
    focusNotification(previous, focusedId);
  }
  reminders.followRow();
}

async function refresh(): Promise<void> {
  const current = ++latestRefresh;
  const [status, settings, notifications, reserved, openError] = await Promise.all([
    invokeCommand("get_status"),
    invokeCommand("get_settings"),
    invokeCommand("get_recent_notifications"),
    invokeCommand("get_reminders"),
    invokeCommand("get_open_error"),
  ]);
  // 先に始めた取得が後から届くと、外したお知らせが戻って見える。
  if (current !== latestRefresh) {
    return;
  }
  applyStatus(status);
  applySettings(settings);
  reminders.update(reserved);
  renderNotifications(notifications);
  applyEmptyState(notifications, settings, status);
  showOpenError(openError ?? "");
}

async function loadAutostart(): Promise<void> {
  const toggle = el<HTMLInputElement>("autostart-toggle");
  const result = el("autostart-result");
  try {
    toggle.checked = await invokeCommand("get_autostart");
    result.textContent = "";
  } catch (err) {
    toggle.disabled = true;
    result.textContent = `取得できませんでした: ${String(err)}`;
  }
}

async function onAutostartChange(): Promise<void> {
  const toggle = el<HTMLInputElement>("autostart-toggle");
  const result = el("autostart-result");
  const desired = toggle.checked;
  toggle.disabled = true;
  result.className = "result";
  result.textContent = "";
  try {
    toggle.checked = await invokeCommand("set_autostart", { enabled: desired });
  } catch (err) {
    toggle.checked = !desired;
    result.className = "result error-text";
    result.textContent = String(err);
  } finally {
    toggle.disabled = false;
  }
}

async function onNotifyAssignedChange(): Promise<void> {
  const toggle = el<HTMLInputElement>("notify-assigned-toggle");
  const result = el("notify-assigned-result");
  toggle.disabled = true;
  result.textContent = "";
  try {
    await invokeCommand("set_notify_assigned", { enabled: toggle.checked });
  } catch (err) {
    result.textContent = String(err);
  } finally {
    // 保存の前に始まった画面の更新が後から届くと、スイッチが前の状態に戻って見える。
    await refresh();
    toggle.disabled = false;
  }
}

function appearanceInputs(): NodeListOf<HTMLInputElement> {
  return document.querySelectorAll<HTMLInputElement>('input[name="appearance"]');
}

async function loadAppearance(): Promise<void> {
  const current = await invokeCommand("get_appearance");
  for (const input of appearanceInputs()) {
    input.checked = input.value === current;
  }
}

async function changeAppearance(appearance: Appearance): Promise<void> {
  const result = el("appearance-result");
  result.className = "result";
  result.textContent = "";
  try {
    await invokeCommand("set_appearance", { appearance });
  } catch (err) {
    result.className = "result error-text";
    result.textContent = String(err);
    await loadAppearance();
  }
}

type SettingSaveCommand = "set_host" | "set_api_key" | "set_poll_interval";

async function saveField<K extends SettingSaveCommand>(
  id: SettingField,
  command: K,
  args: CommandMap[K]["args"],
): Promise<void> {
  const input = el<HTMLInputElement>(id);
  const result = el(`${id}-result`);
  const sent = input.value;
  if (savingValues.get(id) === sent) {
    return;
  }
  savingValues.set(id, sent);
  try {
    const saved = await invokeCommand(command, args);
    // 保存を待つ間に書き換えられた値は残り、次に確定したときに保存する。
    shownValues[id] = sent;
    result.textContent = "";
    applySettings(saved);
  } catch (err) {
    result.textContent = String(err);
  } finally {
    if (savingValues.get(id) === sent) {
      savingValues.delete(id);
    }
  }
}

async function saveHost(): Promise<void> {
  await saveField("host", "set_host", { host: el<HTMLInputElement>("host").value });
}

async function saveApiKey(): Promise<void> {
  const apiKey = el<HTMLInputElement>("api-key").value;
  // 空欄は「保存済みのキーを変えない」を表す。
  if (!apiKey.trim()) {
    el("api-key-result").textContent = "";
    return;
  }
  await saveField("api-key", "set_api_key", { apiKey });
}

async function saveInterval(): Promise<void> {
  const input = el<HTMLInputElement>("interval");
  syncIntervalPresetButtons();
  if (!input.checkValidity()) {
    el("interval-result").textContent = `${input.min} 秒以上の整数を入力してください`;
    return;
  }
  await saveField("interval", "set_poll_interval", { secs: input.valueAsNumber });
}

const SAVE_FIELD: Record<SettingField, () => Promise<void>> = {
  host: saveHost,
  "api-key": saveApiKey,
  interval: saveInterval,
};

function commitField(id: SettingField): void {
  if (el<HTMLInputElement>(id).value === shownValues[id]) {
    el(`${id}-result`).textContent = "";
    return;
  }
  void SAVE_FIELD[id]();
}

function commitFocusedField(): void {
  const id = SETTING_FIELDS.find((field) => field === document.activeElement?.id);
  if (id) {
    commitField(id);
  }
}

async function testConnection(): Promise<void> {
  setError("");
  const button = el<HTMLButtonElement>("test-connection");
  const resultEl = el("connection-result");
  button.disabled = true;
  resultEl.textContent = "接続テスト中…";
  resultEl.className = "result";
  const host = el<HTMLInputElement>("host").value.trim();
  const apiKey = el<HTMLInputElement>("api-key").value;
  try {
    const result = await invokeCommand("test_connection", { host, apiKey });
    if (result.ok) {
      resultEl.className = "result ok-text";
      resultEl.textContent = `接続できました: ${result.userName ?? ""} (${result.userId ?? ""})`;
    } else {
      resultEl.className = "result error-text";
      resultEl.textContent = result.error ?? "接続に失敗しました";
    }
  } catch (err) {
    resultEl.className = "result error-text";
    resultEl.textContent = String(err);
  } finally {
    button.disabled = false;
  }
}

async function openApiKeyPage(): Promise<void> {
  setError("");
  const host = el<HTMLInputElement>("host").value.trim();
  if (!host) {
    const resultEl = el("connection-result");
    resultEl.className = "result error-text";
    resultEl.textContent = "先に Backlog スペースホストを入力してください";
    el<HTMLInputElement>("host").focus();
    return;
  }
  try {
    await invokeCommand("open_api_key_page", { host });
  } catch (err) {
    setError(String(err));
  }
}

async function sendTestNotification(): Promise<void> {
  const button = el<HTMLButtonElement>("send-test-notification");
  const result = el("test-notification-result");
  button.disabled = true;
  result.className = "result";
  result.textContent = "送信中…";
  try {
    await invokeCommand("send_test_notification");
    result.className = "result ok-text";
    result.textContent = "テスト通知を送りました（届かない場合は OS の通知設定を確認してください）";
  } catch (err) {
    result.className = "result error-text";
    result.textContent = String(err);
  } finally {
    button.disabled = false;
  }
}

async function checkNow(): Promise<void> {
  setError("");
  const button = el<HTMLButtonElement>("check-now");
  button.disabled = true;
  try {
    await invokeCommand("check_now");
    await refresh();
  } catch (err) {
    setError(String(err));
  } finally {
    button.disabled = false;
  }
}

async function togglePause(): Promise<void> {
  setError("");
  const button = el<HTMLButtonElement>("toggle-pause");
  button.disabled = true;
  try {
    if (currentStatus?.paused) {
      await invokeCommand("resume_polling");
    } else {
      await invokeCommand("pause_for", { minutes: null });
    }
    await refresh();
  } catch (err) {
    setError(String(err));
  } finally {
    button.disabled = false;
  }
}

async function pauseFor(minutes: number): Promise<void> {
  closeSnoozeMenu();
  setError("");
  const button = el<HTMLButtonElement>("toggle-pause");
  button.disabled = true;
  try {
    await invokeCommand("pause_for", { minutes });
    await refresh();
  } catch (err) {
    setError(String(err));
  } finally {
    button.disabled = false;
  }
}

async function checkUpdate(): Promise<string | null> {
  const version = await invokeCommand("check_update");
  el("update-banner").hidden = version === null;
  if (version !== null) {
    el("update-message").textContent = `Backbell v${version} が利用できます`;
  }
  return version;
}

async function checkUpdateManually(): Promise<void> {
  const button = el<HTMLButtonElement>("check-update");
  const result = el("update-result");
  button.disabled = true;
  result.textContent = "確認中…";
  try {
    const version = await checkUpdate();
    result.textContent = version === null ? "最新版です" : "";
    if (version !== null) {
      el("main").scrollTop = 0;
    }
  } catch (err) {
    result.textContent = String(err);
  } finally {
    button.disabled = false;
  }
}

async function checkUpdateInBackground(): Promise<void> {
  try {
    await checkUpdate();
  } catch (err) {
    console.warn(err);
  }
}

async function installUpdate(): Promise<void> {
  const button = el<HTMLButtonElement>("install-update");
  button.disabled = true;
  button.textContent = "更新中…";
  try {
    await invokeCommand("install_update");
  } catch (err) {
    el("update-message").textContent = String(err);
    button.disabled = false;
    button.textContent = "更新して再起動";
  }
}

function isEditableElement(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement
  );
}

function handleKeydown(event: KeyboardEvent): void {
  const mod = event.metaKey || event.ctrlKey;
  if (mod && event.key.toLowerCase() === "r") {
    event.preventDefault();
    if (currentTab === "inbox") {
      void checkNow();
    }
    return;
  }
  if (mod && event.key === ",") {
    event.preventDefault();
    setTab("settings");
    return;
  }
  if (mod && event.key === "1") {
    event.preventDefault();
    setTab("inbox");
    return;
  }
  if (mod && event.key === "2") {
    event.preventDefault();
    setTab("settings");
    return;
  }
  if (modal.isOpen) {
    if (event.key === "Escape") {
      event.preventDefault();
      modal.close();
    } else if (!mod && !event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
      event.preventDefault();
      modal.move(event.key === "ArrowLeft" ? -1 : 1);
    }
    return;
  }
  if (reminders.isMenuOpen) {
    reminders.handleMenuKey(event);
    return;
  }
  if (event.key === "Escape") {
    const snoozeMenu = el("snooze-menu");
    if (!snoozeMenu.hidden) {
      event.preventDefault();
      closeSnoozeMenu();
      return;
    }
    if (!isEditableElement(event.target)) {
      event.preventDefault();
      void invokeCommand("hide_window");
    }
    return;
  }
  if (
    currentTab === "inbox" &&
    !isEditableElement(event.target) &&
    (event.key === "ArrowDown" || event.key === "ArrowUp") &&
    currentNotifications.length > 0
  ) {
    const items = Array.from(
      document.querySelectorAll<HTMLButtonElement>("ul.notifications .item-main"),
    );
    if (items.length === 0) {
      return;
    }
    event.preventDefault();
    const activeId = notificationIdOf(document.activeElement);
    const activeIndex = currentNotifications.findIndex((item) => item.id === activeId);
    const nextIndex =
      event.key === "ArrowDown"
        ? activeIndex < 0
          ? 0
          : Math.min(activeIndex + 1, items.length - 1)
        : activeIndex <= 0
          ? 0
          : activeIndex - 1;
    items[nextIndex]?.focus();
  }
}

async function main(): Promise<void> {
  renderShell();
  modal = setupNotificationModal(focusNotification);
  reminders = setupReminders((id) => focusNotification(currentNotifications, id));
  setTab(location.hash === "#settings" ? "settings" : "inbox");

  el("tab-inbox").addEventListener("click", () => setTab("inbox"));
  el("tab-settings").addEventListener("click", () => setTab("settings"));
  el("open-settings").addEventListener("click", () => setTab("settings"));
  el("status-settings-action").addEventListener("click", () => setTab("settings"));

  for (const id of SETTING_FIELDS) {
    // change は別アプリへ切り替えただけでも起き、書きかけの値を保存してしまうので使わない。
    // そのときの blur ではフォーカスが欄に残っているので、欄を離れた場合と見分けられる。
    el(id).addEventListener("blur", () => {
      if (document.activeElement?.id !== id) {
        commitField(id);
      }
    });
    el(id).addEventListener("keydown", (event) => {
      // WebKit では、変換を確定する Enter は isComposing が false で keyCode が 229 になる。
      if (event.key === "Enter" && !event.isComposing && event.keyCode !== 229) {
        commitField(id);
      }
    });
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>(".preset-btn")) {
    btn.addEventListener("click", () => {
      el<HTMLInputElement>("interval").value = btn.dataset.intervalSecs ?? "";
      void saveInterval();
    });
  }

  el("test-connection").addEventListener("click", () => {
    void testConnection();
  });
  el("open-api-key-page").addEventListener("click", () => {
    void openApiKeyPage();
  });
  el("send-test-notification").addEventListener("click", () => {
    void sendTestNotification();
  });
  el("autostart-toggle").addEventListener("change", () => {
    void onAutostartChange();
  });
  el("notify-assigned-toggle").addEventListener("change", () => {
    void onNotifyAssignedChange();
  });
  for (const input of appearanceInputs()) {
    input.addEventListener("change", () => {
      const option = APPEARANCES.find(({ value }) => value === input.value);
      if (option) {
        void changeAppearance(option.value);
      }
    });
  }
  el("check-now").addEventListener("click", () => {
    void checkNow();
  });
  el("toggle-pause").addEventListener("click", () => {
    void togglePause();
  });
  el("snooze-trigger").addEventListener("click", (event) => {
    event.stopPropagation();
    toggleSnoozeMenu();
  });
  for (const option of document.querySelectorAll<HTMLButtonElement>("#snooze-menu button")) {
    option.addEventListener("click", () => {
      void pauseFor(Number(option.dataset.snoozeMinutes));
    });
  }
  document.addEventListener("click", (event) => {
    const target = event.target as Node | null;
    if (target && !el("snooze-menu").contains(target) && !el("snooze-trigger").contains(target)) {
      closeSnoozeMenu();
    }
  });

  el("check-update").addEventListener("click", () => {
    void checkUpdateManually();
  });
  el("install-update").addEventListener("click", () => {
    void installUpdate();
  });

  document.addEventListener("keydown", handleKeydown);
  document.addEventListener("contextmenu", (event) => {
    if (isEditableElement(event.target)) {
      return;
    }
    event.preventDefault();
  });

  await listen("status-changed", () => {
    void refresh();
  });
  await listen("window-closing", () => {
    commitFocusedField();
    reminders.closeMenu();
    modal.close();
  });
  await listen<string>("show-tab", (event) => {
    if (event.payload === "settings" || event.payload === "inbox") {
      setTab(event.payload);
    }
  });

  try {
    await Promise.all([refresh(), loadAutostart(), loadAppearance()]);
  } catch (err) {
    setError(`初期化に失敗しました: ${String(err)}`);
  }

  el("current-version").textContent = `バージョン ${await getVersion()}`;
  void checkUpdateInBackground();
  setInterval(() => void checkUpdateInBackground(), UPDATE_CHECK_INTERVAL_MS);
  setInterval(refreshRelativeTimes, RELATIVE_TIME_TICK_MS);
}

void main();
