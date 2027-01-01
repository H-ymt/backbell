import type { DateText } from "./date";

export type Art = "spaces" | "windows" | "brew" | "unread";

export type Plan = { name: string; description: string; art?: Art };

export const UPDATED: DateText = "2027-01-02";

export const building: Plan[] = [];

export const next: Plan[] = [
  {
    name: "複数のスペースに対応",
    description:
      "いま登録できるスペースは 1 つだけです。複数を登録し、お知らせをまとめて受け取れるようにします",
    art: "spaces",
  },
];

export const considering: Plan[] = [
  {
    name: "Windows 版",
    description: "Windows でも、自分宛てのお知らせに気づけるように",
    art: "windows",
  },
  {
    name: "Homebrew に対応",
    description: "Mac のアプリをコマンドで管理するツール「Homebrew」で、インストールできるように",
    art: "brew",
  },
  {
    name: "もっと前の未読も表示",
    description:
      "いま一覧に出るのは、既読を含む最新 100 件のうち、未読のものだけです。それより前の未読も確かめられるように",
    art: "unread",
  },
];
