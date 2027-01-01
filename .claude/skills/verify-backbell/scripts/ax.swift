// macOS のアクセシビリティ API で Backbell を操作する。control-backbell からだけ呼ぶ。
// 名前が一致しない、または複数に一致する場合は何も操作せず失敗する。
import AppKit
import ApplicationServices

func fail(_ message: String, _ code: Int32 = 1) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(code)
}

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func element(_ parent: AXUIElement, _ name: String) -> AXUIElement? {
    guard let value = attribute(parent, name), CFGetTypeID(value) == AXUIElementGetTypeID() else { return nil }
    return (value as! AXUIElement)
}

func string(_ element: AXUIElement, _ name: String) -> String {
    if let value = attribute(element, name) as? String { return value }
    if let value = attribute(element, name) as? NSNumber { return value.stringValue }
    return ""
}

func children(_ element: AXUIElement) -> [AXUIElement] {
    attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? []
}

func descendants(_ root: AXUIElement) -> [AXUIElement] {
    [root] + children(root).flatMap(descendants)
}

func role(_ element: AXUIElement) -> String { string(element, kAXRoleAttribute) }

/// ボタンの中身が複数の要素に分かれる場合は、子の文字をつないだものを名前とみなす。
func name(_ node: AXUIElement) -> String {
    for key in [kAXTitleAttribute, kAXDescriptionAttribute] {
        let text = string(node, key)
        if !text.isEmpty { return text }
    }
    if let label = element(node, kAXTitleUIElementAttribute) {
        let text = descendants(label).map { string($0, kAXValueAttribute) }.joined()
        if !text.isEmpty { return text }
    }
    if role(node) == kAXButtonRole {
        return descendants(node).dropFirst().map { string($0, kAXValueAttribute) }
            .filter { !$0.isEmpty }.joined(separator: " ")
    }
    return ""
}

func windows(_ app: AXUIElement) -> [AXUIElement] {
    attribute(app, kAXWindowsAttribute) as? [AXUIElement] ?? []
}

func dump(_ node: AXUIElement, _ depth: Int = 0) {
    var line = String(repeating: "  ", count: depth) + role(node)
    let label = name(node)
    let value = string(node, kAXValueAttribute)
    let placeholder = string(node, kAXPlaceholderValueAttribute)
    if !label.isEmpty { line += " name=\(label)" }
    if !value.isEmpty { line += " value=\(value)" }
    if !placeholder.isEmpty { line += " placeholder=\(placeholder)" }
    print(line)
    for child in children(node) { dump(child, depth + 1) }
}

func find(_ app: AXUIElement, _ roles: Set<String>, _ target: String) -> AXUIElement {
    let candidates = windows(app).flatMap(descendants).filter { roles.contains(role($0)) }
    let exact = candidates.filter { name($0) == target }
    let matches = exact.isEmpty ? candidates.filter { name($0).contains(target) } : exact
    guard matches.count == 1 else {
        fail("\(target): \(matches.count) 件一致。候補: \(candidates.map(name))")
    }
    return matches[0]
}

func press(_ node: AXUIElement) {
    let result = AXUIElementPerformAction(node, kAXPressAction as CFString)
    guard result == .success else { fail("AXPress に失敗: \(result.rawValue)") }
}

/// メニューバーの項目は MenuBarAgent が表示する。
func menuBarButtons() -> [AXUIElement] {
    NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.MenuBarAgent")
        .flatMap { descendants(AXUIElementCreateApplication($0.processIdentifier)) }
        .filter { role($0) == kAXButtonRole }
}

/// アイコンの中心。ほかの項目に隠れている間は nil。
func visibleTrayIcon(_ app: AXUIElement) -> CGPoint? {
    // 利用者が使っている同じアプリの項目も並ぶので、持ち主の pid で選ぶ。
    for item in menuBarButtons() where ownerPid(item) == ownerPid(app) {
        var origin = CGPoint.zero
        var size = CGSize.zero
        guard let position = attribute(item, kAXPositionAttribute), let extent = attribute(item, kAXSizeAttribute),
            AXValueGetValue(position as! AXValue, .cgPoint, &origin), AXValueGetValue(extent as! AXValue, .cgSize, &size)
        else { continue }
        let center = CGPoint(x: origin.x + size.width / 2, y: origin.y + size.height / 2)
        if let hit = elementAt(center), ownerPid(hit) == ownerPid(app), role(hit) != kAXMenuBarRole { return center }
    }
    return nil
}

/// 幅が足りないと macOS がアイコンを「«」に畳む。利用者と同じく「«」を押して広げる。
func revealTrayIcon(_ app: AXUIElement) -> CGPoint {
    if let center = visibleTrayIcon(app) { return center }
    let agents = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.MenuBarAgent").map(\.processIdentifier)
    if let overflow = menuBarButtons().first(where: { agents.contains(ownerPid($0)) }) {
        AXUIElementPerformAction(overflow, kAXPressAction as CFString)
        for _ in 0..<20 {
            usleep(100_000)
            if let center = visibleTrayIcon(app) { return center }
        }
    }
    fail("メニューバーのアイコンが見えないので押せない")
}

func ownerPid(_ node: AXUIElement) -> pid_t {
    var pid: pid_t = 0
    AXUIElementGetPid(node, &pid)
    return pid
}

func elementAt(_ point: CGPoint) -> AXUIElement? {
    var node: AXUIElement?
    AXUIElementCopyElementAtPosition(AXUIElementCreateSystemWide(), Float(point.x), Float(point.y), &node)
    return node
}

/// アイコンは AXPress に反応せず、実際のクリックでしかメニューを開かない。
/// 開いたメニューはアイコンの真下の要素からたどる。アプリの AXMenuBar は「システム終了」などを含むので見ない。
func openTrayMenu(_ app: AXUIElement) -> AXUIElement {
    let center = revealTrayIcon(app)
    let cursor = CGEvent(source: nil)!.location
    for type in [CGEventType.leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: center, mouseButton: .left)!.post(tap: .cghidEventTap)
        usleep(50_000)
    }
    CGWarpMouseCursorPosition(cursor)

    let below = CGPoint(x: center.x, y: center.y + 40)
    for _ in 0..<20 {
        var node = elementAt(below)
        while let current = node, ownerPid(current) == ownerPid(app) {
            if role(current) == kAXMenuRole { return current }
            node = element(current, kAXParentAttribute)
        }
        usleep(100_000)
    }
    fail("トレイメニューが開かない")
}

/// 通知センターが表示している Backbell の通知。ほかのアプリの通知は返さない。
func notifications() -> [(text: String, stacked: Bool, frame: CGRect)] {
    NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.notificationcenterui")
        .flatMap { descendants(AXUIElementCreateApplication($0.processIdentifier)) }
        .compactMap { node in
            let subrole = string(node, kAXSubroleAttribute)
            let text = string(node, kAXDescriptionAttribute)
            guard subrole.hasPrefix("AXNotificationCenter"), text.hasPrefix("Backbell、") else { return nil }
            var origin = CGPoint.zero
            var size = CGSize.zero
            guard let position = attribute(node, kAXPositionAttribute), let extent = attribute(node, kAXSizeAttribute),
                AXValueGetValue(position as! AXValue, .cgPoint, &origin), AXValueGetValue(extent as! AXValue, .cgSize, &size)
            else { return nil }
            return (text, subrole.hasSuffix("Stack"), CGRect(origin: origin, size: size))
        }
}

func click(_ point: CGPoint) {
    let cursor = CGEvent(source: nil)!.location
    for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)!.post(tap: .cghidEventTap)
        usleep(80_000)
    }
    CGWarpMouseCursorPosition(cursor)
}

/// 動いている途中の通知を押さないよう、全部の位置が 2 回続けて同じになってから選ぶ。
/// 目当ての通知が重なりの下にあれば、重なりを押して広げる。
func settledNotification(_ target: String) -> CGRect {
    var previous: [CGRect] = []
    for _ in 0..<40 {
        usleep(200_000)
        let shown = notifications()
        let frames = shown.map(\.frame)
        defer { previous = frames }
        guard !frames.isEmpty, frames == previous else { continue }
        let matches = shown.filter { !$0.stacked && $0.text.contains(target) }
        if matches.count > 1 { fail("\(target): \(matches.count) 件一致。候補: \(matches.map(\.text))") }
        if let match = matches.first { return match.frame }
        if let stack = shown.first(where: \.stacked) { click(CGPoint(x: stack.frame.midX, y: stack.frame.midY)) }
    }
    fail("\(target): 通知が見つからない。候補: \(notifications().map(\.text))")
}

let args = CommandLine.arguments
guard args.count >= 2 else { fail("usage: ax <command> <pid> [args]", 2) }
if args[1] == "permissions" {
    print("{\"accessibility\": \(AXIsProcessTrusted()), \"screenRecording\": \(CGPreflightScreenCaptureAccess())}")
    exit(0)
}
guard args.count >= 3, let pid = pid_t(args[2]) else { fail("pid が必要", 2) }

if args[1] == "window-id" {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    let own = list.filter {
        $0[kCGWindowOwnerPID as String] as? pid_t == pid && $0[kCGWindowLayer as String] as? Int == 0
    }
    guard let id = own.first?[kCGWindowNumber as String] as? Int else { fail("表示中のウィンドウがない") }
    print(id)
    exit(0)
}

guard AXIsProcessTrusted() else { fail("アクセシビリティ権限がない", 3) }
let app = AXUIElementCreateApplication(pid)

switch (args[1], args.count) {
case ("tree", 3):
    for window in windows(app) { dump(window) }
case ("press", 4):
    press(find(app, [kAXButtonRole, kAXCheckBoxRole, kAXRadioButtonRole,kAXPopUpButtonRole, kAXMenuItemRole], args[3]))
case ("fill", 5):
    let field = find(app, [kAXTextFieldRole, kAXIncrementorRole], args[3])
    AXUIElementSetAttributeValue(field, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    let result = AXUIElementSetAttributeValue(field, kAXValueAttribute as CFString, args[4] as CFString)
    guard result == .success else { fail("入力に失敗: \(result.rawValue)") }
    usleep(200_000)
    let actual = string(field, kAXValueAttribute)
    let masked = string(field, kAXSubroleAttribute) == kAXSecureTextFieldSubrole
    guard masked ? actual.count == args[4].count : actual == args[4] else { fail("入力が反映されない") }
case ("focused", 3):
    // アプリが前面にないと AXFocusedUIElement は空なので、画面の要素から探す。
    let web = windows(app).flatMap(descendants).filter { role($0) != "AXWebArea" }
    guard let node = web.last(where: { string($0, kAXFocusedAttribute) == "1" }) else { fail("フォーカスがない") }
    print("\(role(node)) \(name(node))")
case ("key", 4):
    let codes: [String: CGKeyCode] = [
        "escape": 53, "return": 36, "space": 49, "tab": 48, "left": 123, "right": 124, "down": 125, "up": 126,
    ]
    guard let code = codes[args[3]] else { fail("不明なキー: \(args[3])", 2) }
    // ほかのアプリに入力しないよう、このプロセスだけに送る。
    for down in [true, false] {
        CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!.postToPid(pid)
        usleep(50_000)
    }
case ("close", 3):
    guard let window = windows(app).first, let button = element(window, kAXCloseButtonAttribute) else {
        fail("閉じるボタンがない")
    }
    press(button)
case ("reopen", 3):
    // 起動中のアプリを Finder や Spotlight から開き直したときに、macOS が送るイベント。
    // `open` はバンドル ID で相手を選ぶので、利用者の Backbell に届きうる。pid で送る。
    let event = NSAppleEventDescriptor(
        eventClass: AEEventClass(kCoreEventClass),
        eventID: AEEventID(kAEReopenApplication),
        targetDescriptor: NSAppleEventDescriptor(processIdentifier: pid),
        returnID: AEReturnID(kAutoGenerateReturnID),
        transactionID: AETransactionID(kAnyTransactionID)
    )
    do {
        try event.sendEvent(options: .noReply, timeout: 5)
    } catch {
        fail("開き直しのイベントを送れない: \(error.localizedDescription)")
    }
case ("tray-tree", 3):
    let menu = openTrayMenu(app)
    for item in children(menu) where !name(item).isEmpty {
        print("\(name(item)) enabled=\(string(item, kAXEnabledAttribute))")
    }
    AXUIElementPerformAction(menu, kAXCancelAction as CFString)
case ("tray", 4):
    let menu = openTrayMenu(app)
    let matches = children(menu).filter { name($0) == args[3] }
    guard matches.count == 1 else {
        AXUIElementPerformAction(menu, kAXCancelAction as CFString)
        fail("\(args[3]): メニュー項目が \(matches.count) 件一致")
    }
    press(matches[0])
case ("notifications", 3):
    for item in notifications() { print(item.text) }
case ("notification-center", 3):
    // メニューバー右端の時計を押すと、通知センターが開閉する。
    click(CGPoint(x: NSScreen.screens[0].frame.width - 40, y: 12))
case ("notification-frame", 4):
    let frame = settledNotification(args[3])
    print("\(Int(frame.minX)),\(Int(frame.minY)),\(Int(frame.width)),\(Int(frame.height))")
case ("click-notification", 4):
    let frame = settledNotification(args[3])
    click(CGPoint(x: frame.midX, y: frame.midY))
default:
    fail("不明なコマンド: \(args.dropFirst())", 2)
}
