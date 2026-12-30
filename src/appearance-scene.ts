export type Scheme = "light" | "dark";

interface SceneParts {
  sky: string;
  hill: string;
  body: string;
  lights: string;
  eyes: string;
}

/** 太陽は左、月は右、おばけは中央に置く。「システム」で左右半分ずつ重ねたときに、昼と夜、開いた目と眠った目の両方が見える。 */
const SCENES: Record<Scheme, SceneParts> = {
  light: {
    sky: "#4FD1A1",
    hill: "#93E6C8",
    body: "#FFFFFF",
    lights: `<circle cx="27" cy="27" r="11" fill="#FFD84D" />`,
    eyes: `
      <g fill="#24473B">
        <ellipse cx="41.5" cy="40" rx="5.1" ry="7.2" />
        <ellipse cx="58.5" cy="40" rx="5.1" ry="7.2" />
      </g>`,
  },
  dark: {
    sky: "#1C4034",
    hill: "#2C5B4A",
    body: "#C5DAD1",
    lights: `
      <path d="M130 17a10 10 0 1 0 10 13.5a8.5 8.5 0 0 1-10-13.5Z" fill="#FFD84D" />
      <g fill="#C5DAD1">
        <circle cx="112" cy="14" r="1.2" />
        <circle cx="148" cy="50" r="1.4" />
        <circle cx="24" cy="22" r="1.4" />
        <circle cx="38" cy="42" r="1.1" />
      </g>`,
    eyes: `<path d="M36 40q5.500 5.500 11 0M53 40q5.500 5.500 11 0" fill="none" stroke="#24473B" stroke-width="3" stroke-linecap="round" />`,
  },
};

/** 体の形は、LP で立ち止まっているおばけ（lp/src/components/Icons.astro の still-ghost）と同じ。 */
export function appearanceScene(scheme: Scheme): string {
  const { sky, hill, body, lights, eyes } = SCENES[scheme];
  return `
    <svg class="scene ${scheme}" viewBox="0 0 160 100" aria-hidden="true">
      <rect width="160" height="100" fill="${sky}" />
      ${lights}
      <path d="M0 80C40 66 120 66 160 80V100H0Z" fill="${hill}" />
      <g transform="translate(34 7) scale(0.92)">
        <path d="M23 79V41C23 22 35 10 50 10S77 22 77 41V79C77 83 74.5 85.5 71 85.5C66 85.5 64 81.5 59.5 81.5S54.5 85.5 50 85.5S45 81.5 40.5 81.5S34 85.5 29 85.5C25.5 85.5 23 83 23 79Z" fill="${body}" />
        ${eyes}
      </g>
    </svg>`;
}
