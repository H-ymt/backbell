import type { DateText } from "./date";

export type Art = "spaces" | "windows" | "brew" | "unread";

export type Plan = { name: string; description: string; art?: Art };

export const UPDATED: DateText = "2027-01-02";

export const building: Plan[] = [];

export const next: Plan[] = [
  {
    name: "複数のスペースに対応",
    description: "複数のスペースを登録し、お知らせをまとめて受け取れます",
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
    name: "Homebrew でインストール",
    description: "ほかのアプリと一緒に、コマンドで入れて管理できるように",
    art: "brew",
  },
  {
    name: "もっと前の未読も表示",
    description: "最新 100 件より前に届いた未読のお知らせも、一覧で確かめられるように",
    art: "unread",
  },
];

export const declined: { name: string; reason: string }[] = [
  {
    name: "課題の編集やコメントの投稿",
    reason: "お知らせに気づいて、すぐ開けることに絞ります。書き込みは Backlog の画面で行えます",
  },
  {
    name: "お知らせの内容を集めること",
    reason: "仕事の内容が外に出ないよう、アプリは Backlog と直接やり取りします",
  },
];
