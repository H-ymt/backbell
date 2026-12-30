type Release = {
  version: string;
  /** 公開した日（YYYY-MM-DD）。公開するまでは書かない */
  date?: `${number}-${number}-${number}`;
  summary: string;
  changes: string[];
};

/** 新しい順。コミットの要約ではなく、使う人にとって何が変わったかを書く */
export const releases: Release[] = [
  {
    version: "0.1.0",
    date: "2026-12-30",
    summary: "最初のバージョンです",
    changes: [
      "Backlog の自分宛てのお知らせを、Mac の通知で受け取れます",
      "通知を押すと、課題やプルリクエストがブラウザで開きます",
      "メニューバーで、未読の件数と最新 5 件を確かめられます",
      "集中したいときは、自動確認を一時停止できます",
    ],
  },
];
