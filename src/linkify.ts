/** 日本語は区切りなしで URL に続くことがあるので、URL に使える ASCII の文字だけを取る。角括弧は Backlog 記法の `[[...]]` とみなす。 */
const URL_PATTERN = /https?:\/\/[\w\-.~:/?#@!$&'()*+,;=%]+/g;

/** 文末の句読点と、URL の中で開いていない閉じ括弧は URL に含めない。 */
function trimUrl(raw: string): string {
  let url = raw.replace(/[.,;:!?'*]+$/, "");
  while (url.endsWith(")") && url.split(")").length > url.split("(").length) {
    url = url.slice(0, -1).replace(/[.,;:!?'*]+$/, "");
  }
  return url;
}

export type TextSegment = { kind: "text"; value: string } | { kind: "link"; url: string };

export function tokenizeLinks(text: string): TextSegment[] {
  const segments: TextSegment[] = [];
  let end = 0;
  for (const match of text.matchAll(URL_PATTERN)) {
    const url = trimUrl(match[0]);
    if (!URL.canParse(url)) {
      continue;
    }
    if (match.index > end) {
      segments.push({ kind: "text", value: text.slice(end, match.index) });
    }
    segments.push({ kind: "link", url });
    end = match.index + url.length;
  }
  if (end < text.length) {
    segments.push({ kind: "text", value: text.slice(end) });
  }
  return segments;
}

/** URL だけをリンクにする。ほかは Backlog 記法も含めて書かれたまま出す。 */
export function linkify(text: string): DocumentFragment {
  const fragment = document.createDocumentFragment();
  for (const segment of tokenizeLinks(text)) {
    if (segment.kind === "link") {
      const link = document.createElement("a");
      link.href = segment.url;
      link.textContent = segment.url;
      fragment.append(link);
    } else {
      fragment.append(segment.value);
    }
  }
  return fragment;
}
