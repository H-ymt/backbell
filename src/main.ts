import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./styles.css";
import type {
  AppStatus,
  ConnectionTestResult,
  NotificationItem,
  PublicSettings,
} from "./types";

const DEFAULT_HOST = "globetails.backlog.jp";

type TabId = "inbox" | "settings";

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
  root.innerHTML = `
    <div class="shell">
      <header class="topbar">
        <div class="brand">
          <p class="eyebrow">Tray resident</p>
          <h1>Backlog OS通知</h1>
        </div>
        <div class="topbar-status">
          <span class="badge" id="status-badge" role="status">待機中</span>
          <small id="status-meta">最終確認: まだありません</small>
        </div>
        <div class="quick-actions">
          <button type="button" id="check-now">今すぐ確認</button>
          <button type="button" class="secondary" id="toggle-pause">一時停止</button>
        </div>
      </header>

      <p class="status-line" id="status-message">読み込み中…</p>

      <nav class="tabs" role="tablist" aria-label="表示切替">
        <button type="button" class="tab" role="tab" id="tab-inbox" aria-controls="panel-inbox" aria-selected="true">お知らせ</button>
        <button type="button" class="tab" role="tab" id="tab-settings" aria-controls="panel-settings" aria-selected="false">設定</button>
      </nav>

      <section class="panel" id="panel-inbox" role="tabpanel" aria-labelledby="tab-inbox">
        <div class="panel-head">
          <h2>最近の未読お知らせ</h2>
          <span class="count" id="unread-count">0</span>
        </div>
        <p class="empty" id="notifications-empty">未読お知らせはありません。</p>
        <ul class="notifications" id="notifications-list" aria-label="最近の未読お知らせ"></ul>
      </section>

      <section class="panel" id="panel-settings" role="tabpanel" aria-labelledby="tab-settings" hidden>
        <div class="panel-head">
          <h2>設定</h2>
        </div>
        <form id="settings-form">
          <label for="host">Backlog スペースホスト</label>
          <input id="host" name="host" type="text" autocomplete="off" value="${DEFAULT_HOST}" />

          <label for="api-key">Backlog API キー</label>
          <input id="api-key" name="apiKey" type="password" autocomplete="off" placeholder="未設定" />
          <p class="hint" id="api-key-hint">保存済みキーがある場合、空のまま保存すると既存キーを維持します。</p>

          <label for="interval">ポーリング間隔（秒）</label>
          <input id="interval" name="interval" type="number" min="15" step="1" value="60" />
          <p class="hint" id="interval-hint">最小値は起動後に表示します。デフォルトは 60 秒です。</p>

          <label class="checkbox">
            <input id="first-run-test" name="firstRunTest" type="checkbox" />
            初回起動時にテスト通知を出す
          </label>

          <div class="row">
            <button type="submit" id="save-settings">設定を保存</button>
            <button type="button" class="secondary" id="test-connection">接続テスト</button>
          </div>
          <p id="form-error" role="alert"></p>
          <p id="connection-result" class="feedback"></p>
        </form>
      </section>
    </div>
  `;
}

function setTab(tab: TabId): void {
  const inbox = tab === "inbox";
  el("tab-inbox").setAttribute("aria-selected", inbox ? "true" : "false");
  el("tab-settings").setAttribute("aria-selected", inbox ? "false" : "true");
  el("panel-inbox").hidden = !inbox;
  el("panel-settings").hidden = inbox;
}

function setFormError(message: string): void {
  el("form-error").textContent = message;
}

function applyStatus(status: AppStatus): void {
  el("status-message").textContent = status.message;
  const checked = status.lastCheckedAt ? `最終確認: ${status.lastCheckedAt}` : "最終確認: まだありません";
  el("status-meta").textContent = `${checked} / 未読 ${status.unreadCount} 件`;
  el("unread-count").textContent = String(status.unreadCount);
  const badge = el("status-badge");
  badge.textContent = status.trayLabel;
  badge.className = `badge ${status.kind}`;
  el<HTMLButtonElement>("toggle-pause").textContent = status.paused ? "再開" : "一時停止";
}

function applySettings(settings: PublicSettings): void {
  el<HTMLInputElement>("host").value = settings.host;
  el<HTMLInputElement>("interval").value = String(settings.pollIntervalSecs);
  el<HTMLInputElement>("interval").min = String(settings.minPollIntervalSecs);
  el("interval-hint").textContent =
    `最小 ${settings.minPollIntervalSecs} 秒。デフォルトは 60 秒です。`;
  el<HTMLInputElement>("first-run-test").checked = settings.firstRunTestNotification;
  const keyInput = el<HTMLInputElement>("api-key");
  keyInput.value = "";
  keyInput.placeholder = settings.apiKeySet ? "保存済み（変更する場合のみ入力）" : "未設定";
}

function renderNotifications(items: NotificationItem[]): void {
  const list = el<HTMLUListElement>("notifications-list");
  const empty = el("notifications-empty");
  list.innerHTML = "";
  if (items.length === 0) {
    empty.hidden = false;
    return;
  }
  empty.hidden = true;
  for (const item of items) {
    const li = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "item";
    button.setAttribute("data-notification-id", String(item.id));
    const key = item.issueKey ?? "SPACE";
    const title = item.issueKey ? `${item.issueKey} ${item.summary}` : item.summary;
    button.setAttribute("aria-label", `${title} をブラウザで開く`);
    button.innerHTML = `
      <div class="item-main">
        <span class="pill"></span>
        <div class="item-copy">
          <div class="item-title"></div>
          <div class="item-body"></div>
          <div class="item-meta"></div>
        </div>
      </div>
      <span class="open-hint" aria-hidden="true">開く</span>
    `;
    const pill = button.querySelector(".pill");
    const titleEl = button.querySelector(".item-title");
    const bodyEl = button.querySelector(".item-body");
    const metaEl = button.querySelector(".item-meta");
    if (pill) pill.textContent = key;
    if (titleEl) titleEl.textContent = item.summary;
    if (bodyEl) {
      bodyEl.textContent = item.body ?? "";
      (bodyEl as HTMLElement).hidden = !item.body;
    }
    if (metaEl) {
      const sender = item.senderName ? ` / ${item.senderName}` : "";
      metaEl.textContent = `${item.created ?? "日時不明"}${sender}`;
    }
    button.addEventListener("click", () => {
      void invoke("open_notification", { id: item.id }).catch((err: unknown) => {
        setFormError(String(err));
      });
    });
    li.appendChild(button);
    list.appendChild(li);
  }
}

async function refresh(): Promise<void> {
  const [status, settings, notifications] = await Promise.all([
    invoke<AppStatus>("get_status"),
    invoke<PublicSettings>("get_settings"),
    invoke<NotificationItem[]>("get_recent_notifications"),
  ]);
  applyStatus(status);
  applySettings(settings);
  renderNotifications(notifications);
}

async function saveSettings(event: Event): Promise<void> {
  event.preventDefault();
  setFormError("");
  const host = el<HTMLInputElement>("host").value.trim();
  const apiKey = el<HTMLInputElement>("api-key").value;
  const pollIntervalSecs = Number(el<HTMLInputElement>("interval").value);
  const firstRunTestNotification = el<HTMLInputElement>("first-run-test").checked;
  try {
    const saved = await invoke<PublicSettings>("save_settings", {
      host,
      apiKey,
      pollIntervalSecs,
      firstRunTestNotification,
    });
    applySettings(saved);
    await refresh();
  } catch (err) {
    setFormError(String(err));
  }
}

async function testConnection(): Promise<void> {
  setFormError("");
  const resultEl = el("connection-result");
  resultEl.textContent = "接続テスト中…";
  resultEl.className = "feedback";
  const host = el<HTMLInputElement>("host").value.trim();
  const apiKey = el<HTMLInputElement>("api-key").value;
  try {
    const result = await invoke<ConnectionTestResult>("test_connection", { host, apiKey });
    if (result.ok) {
      resultEl.className = "feedback ok-text";
      resultEl.textContent = `接続できました: ${result.userName ?? ""} (${result.userId ?? ""})`;
    } else {
      resultEl.className = "feedback error-text";
      resultEl.textContent = result.error ?? "接続に失敗しました";
    }
  } catch (err) {
    resultEl.className = "feedback error-text";
    resultEl.textContent = String(err);
  }
}

async function checkNow(): Promise<void> {
  setFormError("");
  try {
    await invoke("check_now");
    await refresh();
  } catch (err) {
    setFormError(String(err));
  }
}

async function togglePause(): Promise<void> {
  setFormError("");
  try {
    await invoke("toggle_pause");
    await refresh();
  } catch (err) {
    setFormError(String(err));
  }
}

async function main(): Promise<void> {
  renderShell();
  el("tab-inbox").addEventListener("click", () => setTab("inbox"));
  el("tab-settings").addEventListener("click", () => setTab("settings"));
  el("settings-form").addEventListener("submit", (event) => {
    void saveSettings(event);
  });
  el("test-connection").addEventListener("click", () => {
    void testConnection();
  });
  el("check-now").addEventListener("click", () => {
    void checkNow();
  });
  el("toggle-pause").addEventListener("click", () => {
    void togglePause();
  });

  await listen("status-changed", () => {
    void refresh();
  });
  await listen("notifications-updated", () => {
    void refresh();
  });

  try {
    await refresh();
  } catch (err) {
    setFormError(`初期化に失敗しました: ${String(err)}`);
  }
}

void main();
