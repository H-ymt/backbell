#!/usr/bin/env python3
"""Mock of the Backlog endpoints used by the PoC. The only write is markAsRead."""
from __future__ import annotations

import argparse
import json
import re
import time
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse


MYSELF = {"id": 1, "userId": "verify-user", "name": "検証ユーザー"}

BASELINE = [
    {
        "id": 10,
        "alreadyRead": False,
        "reason": 1,
        "issue": {"issueKey": "PROJ-1", "summary": "既存の未読"},
        "comment": {"content": "担当が割り当てられました"},
        "sender": {"name": "sender-a"},
        "created": "2026-01-01T00:00:00Z",
    },
    {
        "id": 11,
        "alreadyRead": True,
        "reason": 2,
        "issue": {"issueKey": "PROJ-2", "summary": "既読は無視"},
        "created": "2026-01-01T00:01:00Z",
    },
]

WITH_NEW = [
    {
        "id": 12,
        "alreadyRead": False,
        "reason": 2,
        "issue": {"issueKey": "PROJ-3", "summary": "新着コメント"},
        "comment": {"content": "再現手順を追記しました"},
        "sender": {"name": "sender-b"},
        "created": "2026-01-01T00:02:00Z",
    },
    *BASELINE,
]


def many(newest_id: int) -> list[dict]:
    """newest_id から 1000 までを新しい順に返す。未読は 1000、1001、1080、1081、1100 以降。"""
    return [
        {
            "id": id_,
            "alreadyRead": id_ not in (1000, 1001, 1080, 1081) and id_ < 1100,
            "reason": 2,
            "issue": {"issueKey": f"MANY-{id_}", "summary": f"お知らせ {id_}"},
            "created": "2026-01-01T00:00:00Z",
        }
        for id_ in range(newest_id, 999, -1)
    ]


def pull_request(id_: int, number: int, summary: str, *, repository: bool, issue: bool) -> dict:
    """PR のお知らせ。課題が付いていても、Backlog は最上位の issue と comment を null で返す。"""
    return {
        "id": id_,
        "alreadyRead": False,
        "reason": 11,
        "project": {"projectKey": "PROJ"},
        "issue": None,
        "comment": None,
        "repository": {"name": "sample-app"} if repository else None,
        "pullRequest": {
            "number": number,
            "summary": summary,
            "issue": {"issueKey": "PROJ-9", "summary": "PR に付いた課題"} if issue else None,
        },
        "pullRequestComment": {"id": id_ * 10, "content": "レビューしました"},
        "sender": {"name": "sender-c"},
        "created": "2026-01-01T00:03:00Z",
    }


PR = [
    pull_request(21, 8, "課題付きの PR", repository=True, issue=True),
    pull_request(20, 7, "課題なしの PR", repository=True, issue=False),
    *WITH_NEW,
]
PR_NO_URL = [pull_request(22, 9, "リポジトリ不明の PR", repository=False, issue=True), *PR]


LONG_BODY = "\n".join(
    [
        "確認しました。次の点を直してください。",
        "",
        "* 手順は https://example.com/docs/a_(b)?q=1#top。を見てください",
        "* [[資料>https://example.com/files/1]] と（https://example.com/x）も参照",
        "",
        *[f"{n} 行目の説明です。" for n in range(1, 81)],
        "ここが本文の最後です。",
    ]
)
LONG = [
    {
        "id": 30,
        "alreadyRead": False,
        "reason": 2,
        "issue": {"issueKey": "LONG-1", "summary": "長いコメント"},
        "comment": {"content": LONG_BODY},
        "sender": {"name": "sender-d"},
        "created": "2026-01-01T00:04:00Z",
    },
    *WITH_NEW,
]
LONG_NEW = [
    {
        "id": 31,
        "alreadyRead": False,
        "reason": 1,
        "issue": {"issueKey": "LONG-2", "summary": "本文のないお知らせ"},
        "comment": None,
        "sender": {"name": "sender-e"},
        "created": "2026-01-01T00:05:00Z",
    },
    *LONG,
]


def lp() -> list[dict]:
    """LP に載せる実画面の撮影用。「3分前」のような表示になるよう、時刻は起動時から数える。"""
    rows = [
        (3, 2, "DEMO-12", "ログイン画面の修正", "デザイン担当", "確認をお願いします"),
        (12, 2, "DEMO-15", "見積書の確認", "営業担当", "金額を直しました"),
        (60, 1, "DEMO-18", "バナー画像の差し替え", "制作担当", None),
        (125, 2, "DEMO-9", "採用ページの公開日", "人事担当", "月曜でお願いします"),
        (190, 4, "DEMO-7", "お問い合わせフォームの文言", "広報担当", "送信後の文面を追加しました"),
    ]
    now = datetime.now(timezone.utc)
    return [
        {
            "id": 2000 - index,
            "alreadyRead": False,
            "reason": reason,
            "issue": {"issueKey": key, "summary": summary},
            "comment": {"content": content} if content else None,
            "sender": {"name": sender},
            "created": (now - timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ"),
        }
        for index, (minutes, reason, key, summary, sender, content) in enumerate(rows)
    ]


def stream(seconds: float) -> list[dict]:
    """many に、10 秒ごとに 1 件、合わせて 6 件まで未読を足す。"""
    count = min(int(seconds // 10) + 1, 6)
    return [
        {
            "id": 3000 + n,
            "alreadyRead": False,
            "reason": 2,
            "issue": {"issueKey": f"STREAM-{n}", "summary": f"続けて届くお知らせ {n}"},
            "created": "2026-01-01T00:00:00Z",
        }
        for n in range(count, 0, -1)
    ] + many(1100)


def assigned(id_: int, *, comment: bool) -> dict:
    """今、担当者になったお知らせ。同時に書かれたコメントは、Backlog では別のお知らせにならずここに入る。"""
    return {
        "id": id_,
        "alreadyRead": False,
        "reason": 1,
        "issue": {"issueKey": f"ASSIGN-{id_ - 4000}", "summary": "担当者になった課題"},
        "comment": {"id": id_ * 10, "content": "対応をお願いします" if comment else None},
        "sender": {"name": "sender-f"},
        "created": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }


PAYLOADS = {"many": many(1100), "many-new": many(1101), "pr": PR, "pr-no-url": PR_NO_URL, "long": LONG, "long-new": LONG_NEW, "lp": lp()}
# 選ぶたびに、担当者になったお知らせが 1 件ずつ増える。
ASSIGNED = {"assigned": False, "assigned-comment": True}
# GET は成功する応答の変種。slow は未読一覧を先に決めてから遅れて返し、mark-500 は既読化だけ失敗させる。
GET_OK = {"ok", "slow", "mark-500", "stream", *ASSIGNED, *PAYLOADS}
SLOW_SECONDS = 8
MARK_AS_READ = re.compile(r"/api/v2/notifications/(\d+)/markAsRead")


class Handler(BaseHTTPRequestHandler):
    poll_count = 0
    mode = "ok"
    mode_since = 0.0
    assigned: list[dict] = []
    read_ids: set[int] = set()
    log_path: Path | None = None

    def log_message(self, fmt: str, *args) -> None:
        if self.log_path is None:
            return
        line = fmt % args
        # Never persist query strings; they may contain apiKey.
        if "?" in line:
            line = line.split("?", 1)[0] + "?[redacted]"
        with self.log_path.open("a", encoding="utf-8") as fh:
            fh.write(line + "\n")

    def _send(self, status: int, payload) -> None:
        body = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _rejected(self, query: dict) -> bool:
        if Handler.mode == "drop":
            self.log_message("%s", f"dropped {self.command} {self.path}")
            self.close_connection = True
        elif Handler.mode not in GET_OK:
            self._send(int(Handler.mode), {"errors": [{"message": f"mock {Handler.mode}"}]})
        elif not (query.get("apiKey") or [""])[0]:
            self._send(401, {"errors": [{"message": "Authentication failure."}]})
        else:
            return False
        return True

    def do_GET(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        query = parse_qs(parsed.query)
        if parsed.path == "/health":
            self._send(200, {"ok": True, "pollCount": Handler.poll_count})
            return
        if parsed.path == "/control":
            Handler.mode = query["mode"][0]
            Handler.mode_since = time.monotonic()
            if Handler.mode in ASSIGNED:
                id_ = 4001 + len(Handler.assigned)
                Handler.assigned.insert(0, assigned(id_, comment=ASSIGNED[Handler.mode]))
            self._send(200, {"mode": Handler.mode})
            return
        if self._rejected(query):
            return
        if parsed.path == "/api/v2/users/myself":
            self._send(200, MYSELF)
            return
        if parsed.path == "/api/v2/notifications":
            Handler.poll_count += 1
            if Handler.mode == "stream":
                payload = stream(time.monotonic() - Handler.mode_since)
            elif Handler.mode in ASSIGNED:
                payload = Handler.assigned + WITH_NEW
            else:
                payload = PAYLOADS.get(Handler.mode) or (BASELINE if Handler.poll_count == 1 else WITH_NEW)
            count = int((query.get("count") or ["20"])[0])
            page = [
                {**item, "alreadyRead": item["alreadyRead"] or item["id"] in Handler.read_ids}
                for item in payload[:count]
            ]
            self.log_message("未読: %s", [item["id"] for item in page if not item["alreadyRead"]])
            if Handler.mode == "slow":
                time.sleep(SLOW_SECONDS)
            self._send(200, page)
            return
        self._send(404, {"errors": [{"message": "not found"}]})

    def do_POST(self) -> None:  # noqa: N802
        parsed = urlparse(self.path)
        if self._rejected(parse_qs(parsed.query)):
            return
        target = MARK_AS_READ.fullmatch(parsed.path)
        if target is None:
            self._send(404, {"errors": [{"message": "not found"}]})
        elif Handler.mode == "mark-500":
            self._send(500, {"errors": [{"message": "mock mark-500"}]})
        else:
            Handler.read_ids.add(int(target[1]))
            self.send_response(204)
            self.end_headers()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--log", type=Path, required=True)
    args = parser.parse_args()
    Handler.log_path = args.log
    server = ThreadingHTTPServer((args.host, args.port), Handler)
    server.serve_forever()


if __name__ == "__main__":
    main()
