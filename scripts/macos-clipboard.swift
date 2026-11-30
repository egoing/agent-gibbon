// Test helper: keep every pasteboard representation out of logs and restore it.
import AppKit
import Foundation

enum SnapshotError: Error {
    case invalidArguments
    case incompleteSnapshot
    case invalidSnapshot
    case restoreFailed
}

let offset = CommandLine.arguments.lastIndex(of: "--").map { $0 + 1 } ?? 1
let args = Array(CommandLine.arguments.dropFirst(offset))
guard args.count == 2 else { throw SnapshotError.invalidArguments }
let url = URL(fileURLWithPath: args[1])
let board = NSPasteboard.general

switch args[0] {
case "save":
    let generation = board.changeCount
    guard let sourceItems = board.pasteboardItems else { throw SnapshotError.incompleteSnapshot }
    let items = try sourceItems.map { item -> [String: Data] in
        var values = [String: Data]()
        for type in item.types {
            guard let data = item.data(forType: type) else { throw SnapshotError.incompleteSnapshot }
            values[type.rawValue] = data
        }
        guard !values.isEmpty else { throw SnapshotError.incompleteSnapshot }
        return values
    }
    guard board.changeCount == generation else { throw SnapshotError.incompleteSnapshot }
    let bytes = try PropertyListSerialization.data(fromPropertyList: items, format: .binary, options: 0)
    try bytes.write(to: url, options: .atomic)
    try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
case "restore":
    let snapshot = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), options: [], format: nil)
    guard let values = snapshot as? [[String: Data]] else { throw SnapshotError.invalidSnapshot }
    let items = try values.map { values -> NSPasteboardItem in
        guard !values.isEmpty else { throw SnapshotError.invalidSnapshot }
        let item = NSPasteboardItem()
        for (type, data) in values {
            guard item.setData(data, forType: NSPasteboard.PasteboardType(type)) else {
                throw SnapshotError.restoreFailed
            }
        }
        return item
    }
    board.clearContents()
    if !items.isEmpty && !board.writeObjects(items) { throw SnapshotError.restoreFailed }
default:
    throw SnapshotError.invalidArguments
}
