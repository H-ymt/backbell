export type Scheme = "light" | "dark";

interface SceneParts {
  sky: string;
  body: string;
  lights: string;
  eyes: string;
}

/** 太陽は左、月は右、両目は中央をはさんで置く。「システム」で左右半分ずつ重ねたときに、昼と夜の両方が見える。 */
const SCENES: Record<Scheme, SceneParts> = {
  light: {
    sky: "#4FD1A1",
    body: "#FFFFFF",
    lights: `<circle cx="32" cy="27" r="11" fill="#FFD84D" />`,
    eyes: `
      <g fill="#24473B">
        <ellipse cx="49" cy="43" rx="3.7" ry="5" />
        <ellipse cx="64" cy="43" rx="3.7" ry="5" />
      </g>`,
  },
  dark: {
    sky: "#1C4034",
    body: "#C5DAD1",
    lights: `
      <path d="M126 16a10 10 0 1 0 10 13.5a8.5 8.5 0 0 1-10-13.5Z" fill="#FFD84D" />
      <g fill="#C5DAD1">
        <circle cx="104" cy="16" r="1.2" />
        <circle cx="146" cy="50" r="1.4" />
        <circle cx="24" cy="22" r="1.4" />
        <circle cx="42" cy="38" r="1.1" />
      </g>`,
    eyes: `<path d="M45 42.5q4 4.5 8 0M60 42.5q4 4.5 8 0" fill="none" stroke="#24473B" stroke-width="2.4" stroke-linecap="round" />`,
  },
};

/** 体と目の形は、アプリアイコン（src-tauri/icons/icon.svg）と同じ。 */
export function appearanceScene(scheme: Scheme): string {
  const { sky, body, lights, eyes } = SCENES[scheme];
  return `
    <svg class="scene ${scheme}" viewBox="0 0 160 100" aria-hidden="true">
      <rect width="160" height="100" fill="${sky}" />
      ${lights}
      <g transform="translate(17 16) rotate(14 48 52) scale(1.1)">
        <path d="M48 24C64 24 73 36 74 50C74.5 57 77 61 80 65C84 70 87 80 88 100H10C11 88 13.5 77 17 69C19.5 63.5 21.5 57 22 50C23 36 32 24 48 24Z" fill="${body}" />
        ${eyes}
      </g>
    </svg>`;
}
