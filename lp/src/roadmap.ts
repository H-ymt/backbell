export type Art = "spaces" | "windows" | "brew" | "unread";

export type Plan = { name: string; description: string; art?: Art };

export const building: Plan[] = [];

export const next: Plan[] = [
  {
    name: "複数のスペースに対応",
    description: "スペースを 2 つ以上登録して、お知らせをまとめて受け取れるようにします",
    art: "spaces",
  },
  {
    name: "Homebrew に対応",
    description:
      "Mac のアプリをコマンドで管理するツール「Homebrew」で、インストールできるようにします",
    art: "brew",
  },
];

export const considering: Plan[] = [
  {
    name: "Windows 版",
    description: "Windows でも、自分宛てのお知らせに気づけるように",
    art: "windows",
  },
  {
    name: "もっと前の未読も表示",
    description: "いまの一覧には出ない、最新 100 件より前のお知らせも、未読なら確かめられるように",
    art: "unread",
  },
];
