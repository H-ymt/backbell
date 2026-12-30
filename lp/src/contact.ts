import { env } from "cloudflare:workers";

const FROM = { name: "Backbell お問い合わせ", email: "noreply@backbell.h-ymt.dev" };

export const KINDS = { bug: "不具合の報告", other: "質問・要望" } as const;
export const LIMITS = { message: 5000, environment: 200, email: 254 } as const;

/** 送信に失敗したとき、フォームに書き戻す値 */
export interface Fields {
  kind: keyof typeof KINDS;
  message: string;
  environment: string;
  email: string;
}

export const EMPTY: Fields = { kind: "bug", message: "", environment: "", email: "" };

type Status = 400 | 429 | 502;
type Result = { sent: true } | { sent: false; status: Status; error: string; fields: Fields };

function read(form: FormData): Fields {
  const text = (name: string) => {
    const value = form.get(name);
    return typeof value === "string" ? value.trim() : "";
  };
  const kind = text("kind") === "other" ? "other" : "bug";
  return {
    kind,
    message: text("message"),
    environment: kind === "bug" ? text("environment") : "",
    email: text("email"),
  };
}

function findError({ message, environment, email }: Fields) {
  if (message === "") return "内容を入力してください";
  if (message.length > LIMITS.message) return `内容は ${LIMITS.message} 文字以内で入力してください`;
  if (environment.length > LIMITS.environment)
    return `バージョンは ${LIMITS.environment} 文字以内で入力してください`;
  if (
    email.length > LIMITS.email ||
    (email !== "" && !/^[^\s@<>,;]+@[^\s@<>,;]+\.[^\s@<>,;]+$/.test(email))
  )
    return "メールアドレスの形式を確かめてください";
}

export async function submit(form: FormData, ip: string): Promise<Result> {
  // 人には見えない欄。埋まっていれば自動送信なので、成功したように見せて捨てる
  if (form.get("website")) return { sent: true };

  const fields = read(form);
  const fail = (status: Status, error: string): Result => ({ sent: false, status, error, fields });

  const error = findError(fields);
  if (error) return fail(400, error);
  const { success } = await env.CONTACT_LIMIT.limit({ key: ip });
  if (!success)
    return fail(
      429,
      "続けて送信されたため、受け付けを止めています。1 分ほど待ってから、もう一度送信してください",
    );

  const { kind, message, environment, email } = fields;
  try {
    await env.EMAIL.send({
      from: FROM,
      to: env.CONTACT_TO,
      subject: `[Backbell] ${KINDS[kind]}`,
      text: [
        message,
        "",
        "---",
        `バージョン: ${environment || "記入なし"}`,
        `返信先: ${email || "記入なし"}`,
      ].join("\n"),
      ...(email && { replyTo: email }),
    });
  } catch (cause) {
    console.error("お問い合わせのメールを送信できませんでした", cause);
    return fail(502, "送信できませんでした。時間をおいて、もう一度送信してください");
  }
  return { sent: true };
}
