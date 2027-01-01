export type DateText = `${number}-${number}-${number}`;

export function formatDate(date: DateText) {
  const [year, month, day] = date.split("-").map(Number);
  return `${year}年${month}月${day}日`;
}
