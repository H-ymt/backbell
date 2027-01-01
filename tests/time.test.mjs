import assert from "node:assert/strict";
import test from "node:test";
import { formatAbsoluteTime, formatRelativeTime, formatReminderTime } from "../src/time.ts";

await test("formatRelativeTime returns null for null, empty, or invalid dates", () => {
  const now = new Date(2026, 4, 10, 12, 0, 0);
  assert.equal(formatRelativeTime(null, now), null);
  assert.equal(formatRelativeTime("", now), null);
  assert.equal(formatRelativeTime("not-a-date", now), null);
  assert.equal(formatAbsoluteTime(null), null);
  assert.equal(formatAbsoluteTime("not-a-date"), null);
});

await test("formatRelativeTime formats seconds, minutes, and hours under 24h", () => {
  const now = new Date(2026, 4, 10, 12, 0, 0);
  assert.equal(
    formatRelativeTime(new Date(2026, 4, 10, 11, 59, 15).toISOString(), now),
    "たった今",
  );
  assert.equal(formatRelativeTime(new Date(2026, 4, 10, 11, 45, 0).toISOString(), now), "15分前");
  assert.equal(formatRelativeTime(new Date(2026, 4, 9, 13, 0, 0).toISOString(), now), "23時間前");
});

await test("formatRelativeTime counts calendar days for 昨日 / N日前 (d1fa46b)", () => {
  // 25.5 hours ago across two midnight boundaries is 2 calendar days ago, not 昨日.
  const earlyMorning = new Date(2026, 4, 10, 1, 0, 0);
  const twoCalendarDaysAgo = new Date(2026, 4, 8, 23, 30, 0);
  assert.equal(formatRelativeTime(twoCalendarDaysAgo.toISOString(), earlyMorning), "2日前");

  // 25 hours ago across one midnight boundary is 昨日.
  const lateNight = new Date(2026, 4, 10, 23, 0, 0);
  const yesterday = new Date(2026, 4, 9, 22, 0, 0);
  assert.equal(formatRelativeTime(yesterday.toISOString(), lateNight), "昨日");

  const sixDaysAgo = new Date(2026, 4, 4, 12, 0, 0);
  assert.equal(formatRelativeTime(sixDaysAgo.toISOString(), lateNight), "6日前");
});

await test("formatRelativeTime falls back to short date at 7+ days, past years, and future timestamps", () => {
  const now = new Date(2026, 4, 10, 12, 0, 0);
  const sevenDaysAgo = new Date(2026, 4, 3, 9, 5, 0);
  assert.equal(formatRelativeTime(sevenDaysAgo.toISOString(), now), "5/3 09:05");

  const lastYear = new Date(2025, 11, 20, 18, 30, 0);
  assert.equal(formatRelativeTime(lastYear.toISOString(), now), "2025/12/20 18:30");

  const future = new Date(2026, 4, 10, 13, 0, 0);
  assert.equal(formatRelativeTime(future.toISOString(), now), "5/10 13:00");
});

await test("formatReminderTime distinguishes today, tomorrow (including year rollover), and later dates", () => {
  const now = new Date(2026, 11, 31, 14, 0, 0);
  const sameDay = Math.floor(new Date(2026, 11, 31, 15, 30, 0).getTime() / 1000);
  const nextMorning = Math.floor(new Date(2027, 0, 1, 9, 0, 0).getTime() / 1000);
  const twoDaysLater = Math.floor(new Date(2027, 0, 2, 9, 0, 0).getTime() / 1000);

  assert.equal(formatReminderTime(sameDay, now), "15:30");
  assert.equal(formatReminderTime(nextMorning, now), "明日 9:00");
  assert.equal(formatReminderTime(twoDaysLater, now), "1/2 9:00");
});
