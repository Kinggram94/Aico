#!/usr/bin/env python3
"""Aico 远程 ComfyUI API 冒烟测试（仅标准库）。"""
import argparse
import json
import mimetypes
import os
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

def api(base, path, method="GET", body=None, session=None, raw=None, headers=None):
    url = base.rstrip("/") + path
    data = raw
    if data is None and body is not None:
        data = json.dumps(body).encode("utf-8")
    request = urllib.request.Request(url, data=data, method=method)
    if body is not None:
        request.add_header("Content-Type", "application/json")
    if session:
        request.add_header("Authorization", "Bearer " + session)
    for key, value in (headers or {}).items():
        request.add_header(key, value)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            content = response.read()
            if response.headers.get_content_type() == "application/json":
                return json.loads(content.decode("utf-8"))
            return content
    except urllib.error.HTTPError as error:
        detail = error.read().decode("utf-8", "replace")
        raise SystemExit(f"HTTP {error.code}: {detail}")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--base", default="http://127.0.0.1:4318")
    parser.add_argument("--pair", required=True)
    parser.add_argument("--workflow", default="")
    parser.add_argument("--prompt", default="一只猫坐在窗台上，电影感")
    parser.add_argument("--image", default="")
    parser.add_argument("--poll", type=int, default=2)
    args = parser.parse_args()

    session = api(args.base, "/api/pair", "POST", {"token": args.pair})["session"]
    status = api(args.base, "/api/status", session=session)
    print("status:", status)
    if status.get("protocol", 0) < 2:
        raise SystemExit("Aico 未升级到 protocol 2")

    workflows = api(args.base, "/api/comfy/workflows", session=session)
    runnable = [item for item in workflows["workflows"] if item["runnable"]]
    if not runnable:
        raise SystemExit("没有可运行工作流")
    workflow = next(
        (item for item in runnable if item["filename"] == args.workflow),
        runnable[0],
    )
    print("workflow:", workflow["name"], "| requiresMedia:", workflow["requiresMedia"])

    conversation = api(args.base, "/api/conversations", "POST", {}, session=session)
    conversation_id = conversation["id"]

    attachment_ids = []
    media = []
    if args.image:
        with open(args.image, "rb") as handle:
            payload = handle.read()
        mime = mimetypes.guess_type(args.image)[0] or "application/octet-stream"
        attachment = api(
            args.base,
            f"/api/conversations/{conversation_id}/attachments",
            "POST",
            session=session,
            raw=payload,
            headers={
                "Content-Type": mime,
                "X-Filename": urllib.parse.quote(os.path.basename(args.image)),
            },
        )
        attachment_ids.append(attachment["id"])
        target = (workflow.get("mediaTargets") or [{}])[0]
        media.append(
            {
                "attachmentId": attachment["id"],
                "slot": target.get("nodeId"),
            }
        )
        print("uploaded:", attachment["id"], attachment.get("width"), attachment.get("height"))

    if workflow.get("requiresMedia") and not media:
        raise SystemExit("该工作流需要素材，请传 --image")

    request = {
        "conversationId": conversation_id,
        "filename": workflow["filename"],
        "prompt": args.prompt,
        "attachmentIds": attachment_ids,
        "media": media,
    }
    if workflow.get("supportsResolution") and workflow.get("resolution"):
        request["aspectRatio"] = workflow["resolution"].get("currentRatio") or "1:1"
        request["megapixels"] = workflow["resolution"].get("currentMegapixels") or 1.0
    run = api(args.base, "/api/comfy/runs", "POST", request, session=session)
    print("run:", run)

    since = 0
    attachments = []
    deadline = time.time() + 600
    while time.time() < deadline:
        events = api(
            args.base,
            f"/api/runs/{run['runId']}/events?since={since}",
            session=session,
        )
        for event in events["events"]:
            kind = event.get("type")
            if kind == "status":
                print("status:", event.get("message"))
            elif kind == "generation":
                print("generation:", event.get("phase"), event.get("queuePosition"))
            elif kind == "artifact":
                attachments = event.get("attachments") or attachments
            elif kind == "done":
                assistant = event.get("assistantMessage") or {}
                metadata = assistant.get("metadata") or {}
                attachments = metadata.get("attachments") or attachments
            elif kind in ("error", "cancelled"):
                print("finished:", kind, event.get("message", ""))
        since = events["next"]
        if events["finished"]:
            break
        time.sleep(args.poll)

    if attachments:
        target = attachments[0]
        data = api(
            args.base,
            f"/api/attachments/{target['id']}",
            session=session,
        )
        path = os.path.join(tempfile.gettempdir(), target.get("name") or "aico-result")
        with open(path, "wb") as handle:
            handle.write(data)
        print("saved:", path)
    else:
        print("no artifact event; check conversation messages")

if __name__ == "__main__":
    main()
