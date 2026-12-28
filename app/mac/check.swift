// Tries the built Mac app as a person would: opens files the way Finder does, presses its buttons through the Mac's
// accessibility features, and types its shortcuts. For a build machine, where nothing else is open.
//
//     swift app/mac/check.swift "path/to/Prism SEM.app" <folder for pictures>

import AppKit
import ApplicationServices

let app = URL(fileURLWithPath: CommandLine.arguments[1]).standardizedFileURL
let out = URL(fileURLWithPath: CommandLine.arguments[2]).standardizedFileURL
let bundle = Bundle(url: app)!.bundleIdentifier!
let folder = FileManager.default.temporaryDirectory.appendingPathComponent("Prism SEM é \(getpid())")
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)

func say(_ s: String) { print(s); fflush(stdout) }

func run(_ tool: String, _ args: [String]) {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: tool)
    p.arguments = args
    try? p.run()
    p.waitUntilExit()
}

func picture(_ name: String) { run("/usr/sbin/screencapture", ["-x", out.appendingPathComponent("\(name).png").path]) }

func fail(_ why: String) -> Never {
    picture("failed")
    say("::error::\(why)")
    tree().forEach { say("  \($0.role)  \($0.words.joined(separator: " | "))") }
    exit(1)
}

func until(_ what: String, seconds: Double = 30, _ done: () -> Bool) {
    let end = Date().addingTimeInterval(seconds)
    while !done() {
        if Date() > end { fail("Waited in vain: \(what)") }
        Thread.sleep(forTimeInterval: 0.4)
    }
}

// ---------------------------------------------------------------- the program

func program() -> NSRunningApplication? {
    RunLoop.current.run(until: Date().addingTimeInterval(0.05))
    return NSRunningApplication.runningApplications(withBundleIdentifier: bundle).first { !$0.isTerminated }
}

func open(_ files: [URL] = []) { run("/usr/bin/open", ["-a", app.path] + files.map(\.path)) }

// ---------------------------------------------------------------- what it shows

struct Seen { let element: AXUIElement; let role: String; let words: [String] }

func get(_ e: AXUIElement, _ name: String) -> CFTypeRef? {
    var v: CFTypeRef?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}

func tree() -> [Seen] {
    guard let p = program() else { return [] }
    var all: [Seen] = []
    func walk(_ e: AXUIElement, _ depth: Int) {
        let words = [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].compactMap { get(e, $0) as? String }.filter { !$0.isEmpty }
        all.append(Seen(element: e, role: get(e, kAXRoleAttribute) as? String ?? "", words: words))
        if depth < 60, all.count < 6000 { for c in get(e, kAXChildrenAttribute) as? [AXUIElement] ?? [] { walk(c, depth + 1) } }
    }
    for w in get(AXUIElementCreateApplication(p.processIdentifier), kAXWindowsAttribute) as? [AXUIElement] ?? [] { walk(w, 0) }
    return all
}

func shows(_ text: String) -> Bool { tree().contains { $0.words.contains { $0.contains(text) } } }

func press(_ name: String) {
    var found: Seen?
    until("a button \"\(name)\"") {
        found = tree().first { ["AXButton", "AXPopUpButton", "AXMenuButton"].contains($0.role) && $0.words.contains(name) }
        return found != nil
    }
    AXUIElementPerformAction(found!.element, kAXPressAction as CFString)
    Thread.sleep(forTimeInterval: 0.6)
}

// ---------------------------------------------------------------- the keyboard

func key(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
    program()?.activate()
    Thread.sleep(forTimeInterval: 0.4)
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!
        e.flags = flags
        e.post(tap: .cghidEventTap)
    }
    Thread.sleep(forTimeInterval: 0.6)
}

func type(_ text: String) {
    for c in text {
        for down in [true, false] {
            let e = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)!
            // Without this, a Command key pressed just before would still count as down.
            e.flags = []
            e.keyboardSetUnicodeString(stringLength: String(c).utf16.count, unicodeString: Array(String(c).utf16))
            e.post(tap: .cghidEventTap)
        }
        Thread.sleep(forTimeInterval: 0.03)
    }
}

let (A, S, Q, slash, enter): (CGKeyCode, CGKeyCode, CGKeyCode, CGKeyCode, CGKeyCode) = (0, 1, 12, 44, 36)

// ---------------------------------------------------------------- the check

if !AXIsProcessTrusted() { say("::warning::macOS may refuse to let this check press buttons here.") }

open()
until("the first screen") { shows("Start with your data") }
picture("1-start")

press("Open an example")
press("Open")
until("the Model screen") { shows("Estimate") }
key(enter, .maskCommand)
until("the results") { shows("35.63") }
picture("2-results")
say("An example was opened, and estimated with Cmd+Return: chi-square 35.63.")

NSPasteboard.general.clearContents()
press("Copy for Word")
until("the copied tables") { (NSPasteboard.general.string(forType: .html) ?? "").contains("<table") && !(NSPasteboard.general.string(forType: .string) ?? "").isEmpty }
say("Tables were copied with their formatting.")

key(slash, [.maskCommand, .maskShift])
until("the help page about the results") { shows("Reading the fit") }
picture("3-help")

key(Q, .maskCommand)
until("the question about unsaved work") { shows("Save changes first?") }
picture("4-quit-asks")
press("Cancel")
say("Cmd+Q asked about unsaved work.")

// The Mac's own save panel. The project goes to the folder the panel offers.
let name = "Prism SEM check \(getpid())"
key(S, .maskCommand)
Thread.sleep(forTimeInterval: 3)
picture("5-save-panel")
key(A, .maskCommand)
type(name)
key(enter)
until("the project's name in the window") { shows("Saved \(name)") || shows(name) }
let home = FileManager.default.homeDirectoryForCurrentUser
let saved = ["Documents", "Desktop", "Downloads", ""].map { home.appendingPathComponent($0).appendingPathComponent("\(name).psem") }.first { FileManager.default.fileExists(atPath: $0.path) }
guard let saved else { fail("The saved project is not where the panel offered to put it.") }
let project = folder.appendingPathComponent("Étude 1.psem")
try FileManager.default.moveItem(at: saved, to: project)
key(Q, .maskCommand)
until("the end of the program") { program() == nil }
say("The project was saved, and Cmd+Q ended the program.")

run("/usr/bin/open", ["-a", app.path, project.path])
until("the project's results") { shows("35.63") && shows("Étude 1") }
say("The project opened from Finder, with its results.")

let data = folder.appendingPathComponent("some data.csv")
try ("x,y\n" + (0..<40).map { "\($0 % 7),\(($0 * 3) % 11)" }.joined(separator: "\n")).write(to: data, atomically: true, encoding: .utf8)
open([data])
until("the data in the running program") { shows("some data.csv") && shows("Add x to the diagram") }
picture("6-data-file")
say("A data file handed to the running program became a new project.")

open([project])
until("the question about the new project") { shows("Save changes first?") }
press("Don't save")
until("the project again") { shows("35.63") && shows("Étude 1") }
key(Q, .maskCommand)
until("the end of the program") { program() == nil }
let copies = home.appendingPathComponent("Library/Application Support/\(bundle)/recovery")
let left = (try? FileManager.default.contentsOfDirectory(atPath: copies.path)) ?? []
if !left.isEmpty { fail("Copies of unwanted work were kept: \(left)") }
try? FileManager.default.removeItem(at: folder)
say("It went back to the project, and ended without leaving copies.")
