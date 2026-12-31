/**
 * Keyline Icons (https://keylineicons.com/) の図形。ライセンス文は public/licenses/keyline-icons.txt に置き、アプリに同梱する。
 * キーは Keyline での名前。`icon-outline` と `icon-fill` は、選択状態に応じて CSS で片方だけ表示する。
 */
const SHAPES = {
  bell: `<path class="icon-outline" d="M12 3C14.7614 3 17 5.23858 17 8C17 13 19 14 19 15C19 15.5523 18.5523 16 18 16H6C5.44772 16 5 15.5523 5 15C5 14 7 13 7 8C7 5.23858 9.23858 3 12 3Z"/><path class="icon-fill" fill="currentColor" stroke="none" d="M12 2C15.3137 2 18 4.68629 18 8C18 10.3517 18.4669 11.6977 18.8944 12.5528C19.1215 13.007 19.3311 13.3166 19.545 13.673C19.7216 13.9674 20 14.4387 20 15C20 16.1046 19.1046 17 18 17H6C4.8954 17 4 16.1046 4 15C4 14.4387 4.2784 13.9674 4.455 13.673C4.6689 13.3166 4.8785 13.007 5.1056 12.5528C5.5331 11.6977 6 10.3517 6 8C6 4.68629 8.68629 2 12 2Z"/><path d="M10.2679 20C10.6252 20.6188 11.2855 21 12 21C12.7145 21 13.3748 20.6188 13.7321 20"/>`,
  "sliders-2-horizontal": `<path class="icon-outline" d="M6 7C6 5.3431 7.3431 4 9 4L11 4C12.6569 4 14 5.3431 14 7C14 8.6569 12.6569 10 11 10L9 10C7.3431 10 6 8.6569 6 7ZM10 17C10 15.3431 11.3431 14 13 14L15 14C16.6569 14 18 15.3431 18 17C18 18.6569 16.6569 20 15 20L13 20C11.3431 20 10 18.6569 10 17Z"/><path class="icon-fill" fill="currentColor" stroke="none" d="M9 3L11 3C13.2091 3 15 4.7909 15 7C15 9.2091 13.2091 11 11 11L9 11C6.7909 11 5 9.2091 5 7C5 4.7909 6.7909 3 9 3ZM13 13L15 13C17.2091 13 19 14.7909 19 17C19 19.2091 17.2091 21 15 21L13 21C10.7909 21 9 19.2091 9 17C9 14.7909 10.7909 13 13 13Z"/><path d="M3 7H6M14 7H21M3 17H10M18 17H21"/>`,
  "arrow-up-right": `<path d="M6 6H17.5C17.77614 6 18 6.22386 18 6.5V18M7.2 16.8L17.4 6.6"/>`,
  "chevron-down": `<path d="M6 9L12 15L18 9"/>`,
  "chevron-left": `<path d="M15 6L9 12L15 18"/>`,
  "chevron-right": `<path d="M9 6L15 12L9 18"/>`,
  clock: `<path d="M12 6L12 12L17 12M12 2C17.5228 2 22 6.47715 22 12C22 17.5228 17.5228 22 12 22C6.47715 22 2 17.5228 2 12C2 6.47715 6.47715 2 12 2Z"/>`,
  x: `<path d="M7 7L17 17M17 7L7 17"/>`,
} as const;

/** 描画後の線幅は、サイズによらず 1.5px になる。 */
export function icon(name: keyof typeof SHAPES, size: 12 | 16): string {
  const strokeWidth = (1.5 * 24) / size;
  return `<svg viewBox="0 0 24 24" width="${size}" height="${size}" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="${strokeWidth}" stroke-linecap="round" stroke-linejoin="round">${SHAPES[name]}</svg>`;
}
