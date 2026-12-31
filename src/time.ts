export function formatAbsoluteTime(value: string | null): string | null {
  if (!value) {
    return null;
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return null;
  }
  return new Intl.DateTimeFormat("ja-JP", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

function formatShortTime(date: Date): string {
  const thisYear = date.getFullYear() === new Date().getFullYear();
  return new Intl.DateTimeFormat("ja-JP", {
    year: thisYear ? undefined : "numeric",
    month: "numeric",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

/** 日付が何回変わったか。経過時間ではなく暦で数える。 */
function calendarDaysSince(date: Date): number {
  const today = new Date().setHours(0, 0, 0, 0);
  const day = new Date(date).setHours(0, 0, 0, 0);
  return Math.round((today - day) / 86_400_000);
}

/** 再通知する時刻（UNIX 秒）を「15:30」「明日 9:00」「1/3 9:00」の形にする。 */
export function formatReminderTime(at: number): string {
  const date = new Date(at * 1000);
  const time = new Intl.DateTimeFormat("ja-JP", { hour: "numeric", minute: "2-digit" }).format(
    date,
  );
  const days = calendarDaysSince(date);
  if (days === 0) {
    return time;
  }
  return days === -1 ? `明日 ${time}` : `${date.getMonth() + 1}/${date.getDate()} ${time}`;
}

export function formatRelativeTime(value: string | null): string | null {
  if (!value) {
    return null;
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return null;
  }
  const diffSecs = Math.floor((Date.now() - date.getTime()) / 1000);
  if (diffSecs < 0) {
    return formatShortTime(date);
  }
  if (diffSecs < 60) {
    return "たった今";
  }
  const diffMins = Math.floor(diffSecs / 60);
  if (diffMins < 60) {
    return `${diffMins}分前`;
  }
  const diffHours = Math.floor(diffMins / 60);
  if (diffHours < 24) {
    return `${diffHours}時間前`;
  }
  const diffDays = calendarDaysSince(date);
  if (diffDays === 1) {
    return "昨日";
  }
  if (diffDays < 7) {
    return `${diffDays}日前`;
  }
  return formatShortTime(date);
}
