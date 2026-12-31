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

/** URL だけをリンクにする。ほかは Backlog 記法も含めて書かれたまま出す。 */
export function linkify(text: string): DocumentFragment {
  const fragment = document.createDocumentFragment();
  let end = 0;
  for (const match of text.matchAll(URL_PATTERN)) {
    const url = trimUrl(match[0]);
    if (!URL.canParse(url)) {
      continue;
    }
    const link = document.createElement("a");
    link.href = url;
    link.textContent = url;
    fragment.append(text.slice(end, match.index), link);
    end = match.index + url.length;
  }
  fragment.append(text.slice(end));
  return fragment;
}
