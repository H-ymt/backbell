export interface Question {
  question: string;
  answer: string;
  top?: true;
  id?: string;
}

export const FAQ: { title: string; id?: string; questions: Question[] }[] = [
  {
    title: "導入する前に",
    questions: [
      {
        question: "Backbell って何？",
        answer:
          "Backlog の自分宛てのお知らせだけを、Mac の通知とメニューバーで受け取れる非公式アプリです",
      },
      {
        question: "本当に無料？アカウント登録は必要？",
        answer:
          "個人でも仕事でも無料で使え、アカウント登録も不要です。Backlog の API&nbsp;キーを入力するだけで始められます",
      },
      {
        question: "API キーって何？どこでもらえる？",
        answer:
          "アプリが Backlog につなぐための鍵です。Backbell の設定画面で Backlog のアドレスを入力し、「Backlog で API&nbsp;キーを発行」を押すと、発行ページがブラウザで開きます",
      },
      {
        top: true,
        id: "first-open",
        question: "警告が出て開けないときは？",
        answer:
          "Apple の事前確認（公証）を受けていないアプリに初回だけ出る警告です。警告が出たらアプリをゴミ箱に入れずに閉じ、1&nbsp;時間以内にシステム設定の「プライバシーとセキュリティ」から「このまま開く」を選んでください。続けて確認画面で許可し、Mac のパスワードを入力すると開けます。ただし、会社が管理する Mac では許可できないことがあります",
      },
      {
        top: true,
        question: "社内の Backlog につないで大丈夫？",
        answer:
          "課題やコメントを書き換えることはなく、接続先も <code>backlog.jp</code>・<code>backlog.com</code>・<code>backlogtool.com</code> に限定しています。API&nbsp;キーは設定ファイルには書かず Mac のキーチェーンに保存し、アプリの更新も正規の配布元のものかを自動で確かめてから適用します。ソースコードは GitHub で公開していますが、会社で非公式アプリや API&nbsp;キーを使ってよいか気になる場合は管理者に確認してください",
      },
      {
        top: true,
        question: "お知らせの内容が開発者に送られることはない？",
        answer:
          "アプリが Backlog と直接やり取りして開発者のサーバーは通らないため、お知らせの内容が送られることはありません。Backlog のほかに通信するのも、アプリの更新を確認・ダウンロードするための GitHub だけです",
      },
      {
        top: true,
        question: "複数のスペースで使える？",
        answer: "現在、登録できるスペースは 1 つだけです",
      },
      {
        top: true,
        question: "Windows でも使える？",
        answer:
          "現在は Mac 版のみ配布しており、Windows 版の配布は検討中です（開発者向けには、ソースコードからの起動手順を GitHub で公開しています）",
      },
    ],
  },
  {
    title: "通知について",
    questions: [
      {
        top: true,
        question: "どんなときに通知が届く？",
        answer:
          "課題の担当者になったとき、課題やプルリクエストにコメントが付いたときなど、Backlog の自分宛てのお知らせに新着があったときに届きます",
      },
      {
        question: "通知をクリックすると課題が開く？",
        answer:
          "はい、課題やプルリクエストがブラウザで開き、Backlog 側でも既読になります。ただし 3&nbsp;件以上を 1&nbsp;通にまとめた通知では、アプリのお知らせ画面が開きます",
      },
      {
        question: "入れた瞬間に、たまっていた未読が全部通知される？",
        answer:
          "いいえ、初めて確認した時点でたまっていた未読は通知せず、そのあとの新着から通知します",
      },
      {
        question: "通知が多すぎない？",
        answer:
          "一度に 3&nbsp;件以上届いたときは 1&nbsp;通にまとめるほか、「30&nbsp;分」「1&nbsp;時間」「再開するまで」から選んで一時停止することもできます",
      },
      {
        question: "一時停止中や Mac を閉じている間に届いたお知らせは？",
        answer: "再開したあとや、Mac を開いたあとの最初の確認で、まだ未読のものを通知します",
      },
      {
        question: "ウィンドウを閉じても通知は届く？",
        answer:
          "はい、ウィンドウを閉じてもメニューバーで動き続けます。完全に止めたいときは、メニューバーのアイコンから「終了」を選んでください",
      },
    ],
  },
  {
    title: "アプリの画面について",
    questions: [
      {
        question: "Backlog 側も既読になる？",
        answer: "はい、アプリやメニューバーから開いたお知らせは既読になります",
      },
      {
        question: "ブラウザやスマホで読んだお知らせはどうなる？",
        answer: "Backlog で既読になっていれば、次の確認で Backbell の未読一覧からも消えます",
      },
      {
        question: "未読一覧に全部のお知らせが表示される？",
        answer: "既読を含む最新&nbsp;100&nbsp;件のお知らせのうち、未読のものだけが表示されます",
      },
      {
        question: "ダークモードに対応してる？",
        answer: "はい、ライト・ダーク・システムの 3 つから選べます",
      },
    ],
  },
  {
    title: "困ったとき",
    id: "trouble",
    questions: [
      {
        question: "通知が表示されない",
        answer:
          "Mac のシステム設定にある「通知」で Backbell を許可し、アプリの設定画面の「テスト通知を送る」で確かめてください。集中モード中は macOS が通知を表示しないこともあります",
      },
      {
        question: "「認証に失敗しました」と表示される",
        answer:
          "API&nbsp;キーが間違っているか、Backlog で削除された可能性があります。設定画面から API&nbsp;キーを発行し直して入力し、「接続テスト」で確かめてください",
      },
      {
        question: "更新したら、キーチェーンのパスワードを求められた",
        answer:
          "更新すると macOS に別のアプリとして扱われることがあり、保存した API&nbsp;キーを読み取るために確認が出ます。Mac のログインパスワードを入力して「常に許可」を選んでください",
      },
      {
        question: "使うのをやめたいときは？",
        answer:
          "設定画面で自動起動をオフにしてからメニューバーのアイコンで「終了」を選び、アプリをゴミ箱に入れてください。API&nbsp;キーは Mac のキーチェーンに残るため、Backlog の個人設定で発行した API&nbsp;キーも削除しておくと確実です",
      },
    ],
  },
];
