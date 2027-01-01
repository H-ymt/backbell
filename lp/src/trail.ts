export type Side = "left" | "right" | "none";

const SWAY = 0.27;
const DIRECTION = { left: -1, none: 0, right: 1 };

export function swayRatio(side: Side, progress: number) {
  return DIRECTION[side] * SWAY * Math.sin(Math.PI * progress) ** 2;
}
