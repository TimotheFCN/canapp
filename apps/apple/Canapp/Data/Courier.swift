import Foundation

/// Where the downloads are on this device, each in a folder of its own.
nonisolated enum Disk {
    static let root: URL = {
        var folder = URL.applicationSupportDirectory.appending(path: "Downloads", directoryHint: .isDirectory)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        // The server has them all.
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? folder.setResourceValues(values)
        return folder
    }()

    static func folder(_ id: String) -> URL { root.appending(path: id, directoryHint: .isDirectory) }
    static func file(_ id: String, _ name: String) -> URL { folder(id).appending(path: name) }

    static func has(_ id: String, _ name: String) -> Bool {
        FileManager.default.fileExists(atPath: file(id, name).path)
    }

    /// In bytes, with what the system can remove for us.
    static var free: Int {
        #if os(iOS)
            let key = URLResourceKey.volumeAvailableCapacityForImportantUsageKey
            let free = try? root.resourceValues(forKeys: [key]).volumeAvailableCapacityForImportantUsage
            if let free { return Int(free) }
        #endif
        return .max
    }

    static var whole: Int? { try? root.resourceValues(forKeys: [.volumeTotalCapacityKey]).volumeTotalCapacity }

    static func size(_ id: String, _ name: String) -> Int? {
        try? file(id, name).resourceValues(forKeys: [.fileSizeKey]).fileSize
    }
}

/// What brings the files here.
protocol Carrier: AnyObject {
    /// Those on their way, as "id/name".
    func carried() async -> Set<String>
    func carry(_ parcel: String, _ request: URLRequest, anywhere: Bool)
    /// Only for now: what came of them is kept.
    func putDown() async
    func drop(_ id: String) async
}

/// Asks the system for the files. It goes on when the app is left, and starts it again when they are there.
nonisolated final class Courier: NSObject, Carrier, URLSessionDownloadDelegate {
    enum News: Sendable {
        /// How much of a film has come, from 0 to 1.
        case came(id: String, share: Double)
        case arrived(id: String)
        /// Well or not, it is not on its way any more.
        case over(parcel: String)
        /// All that the system started the app for was told.
        case told(session: String)
    }

    /// What the system wants to hear once the app has done what it was started for.
    @MainActor static var done: [String: () -> Void] = [:]

    typealias Tell = @MainActor @Sendable (News) -> Void

    private let tell: Tell
    private nonisolated(unsafe) var home: URLSession!
    private nonisolated(unsafe) var anywhere: URLSession!

    init(tell: @escaping Tell) {
        self.tell = tell
        super.init()
        home = session("downloads", anywhere: false)
        anywhere = session("downloads.anywhere", anywhere: true)
    }

    private func session(_ name: String, anywhere: Bool) -> URLSession {
        let id = "\(Bundle.main.bundleIdentifier ?? "canapp").\(name)"
        let settings = URLSessionConfiguration.background(withIdentifier: id)
        settings.allowsCellularAccess = anywhere
        settings.allowsExpensiveNetworkAccess = anywhere
        // The server answers when it has the file. The system asks again by itself when this is over, which also
        // notices a connection that was lost meanwhile.
        settings.timeoutIntervalForRequest = Self.patience
        settings.httpMaximumConnectionsPerHost = 8
        settings.httpShouldSetCookies = false
        settings.httpAdditionalHeaders = ["user-agent": ThisDevice.name]
        settings.urlCache = nil
        return URLSession(configuration: settings, delegate: self, delegateQueue: nil)
    }

    private static let patience = 300.0
    private static let rest = ".rest"

    private func tasks() async -> [URLSessionTask] { await home.allTasks + anywhere.allTasks }

    func carried() async -> Set<String> {
        Set(await tasks().filter { $0.state != .completed }.compactMap(\.taskDescription))
    }

    func carry(_ parcel: String, _ request: URLRequest, anywhere: Bool) {
        let session: URLSession = anywhere ? self.anywhere : home
        var request = request
        request.timeoutInterval = Self.patience
        let rest = Disk.root.appending(path: parcel + Self.rest)
        let known = try? Data(contentsOf: rest)
        try? FileManager.default.removeItem(at: rest)
        let task = known.map(session.downloadTask(withResumeData:)) ?? session.downloadTask(with: request)
        task.taskDescription = parcel
        task.resume()
    }

    private func keep(_ rest: Data?, of parcel: String?) {
        guard let rest, let parcel else { return }
        // Nothing if its folder is gone.
        try? rest.write(to: Disk.root.appending(path: parcel + Self.rest))
    }

    func putDown() async {
        for case let task as URLSessionDownloadTask in await tasks() {
            keep(await task.cancelByProducingResumeData(), of: task.taskDescription)
        }
    }

    func drop(_ id: String) async {
        for task in await tasks() where task.taskDescription?.hasPrefix(id + "/") == true { task.cancel() }
    }

    // MARK: - What the system says

    func urlSession(
        _ session: URLSession, downloadTask task: URLSessionDownloadTask, didWriteData new: Int64,
        totalBytesWritten all: Int64, totalBytesExpectedToWrite size: Int64
    ) {
        guard let id = Self.film(task), size > 0 else { return }
        // It says so for every few kilobytes.
        let steps = { (bytes: Int64) in bytes * 200 / size }
        guard steps(all) != steps(all - new) else { return }
        say(.came(id: id, share: Double(all) / Double(size)))
    }

    /// The file is only there until this returns.
    func urlSession(
        _ session: URLSession, downloadTask task: URLSessionDownloadTask, didFinishDownloadingTo location: URL
    ) {
        guard let parcel = task.taskDescription, let status = (task.response as? HTTPURLResponse)?.statusCode,
            200..<300 ~= status
        else { return }
        let to = Disk.root.appending(path: parcel)
        try? FileManager.default.removeItem(at: to)
        // Nobody wants it any more if its folder is gone.
        guard (try? FileManager.default.moveItem(at: location, to: to)) != nil else { return }
        say(.arrived(id: String(parcel.prefix { $0 != "/" })))
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
        guard let parcel = task.taskDescription else { return }
        keep((error as? URLError)?.downloadTaskResumeData, of: parcel)
        say(.over(parcel: parcel))
    }

    func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        guard let id = session.configuration.identifier else { return }
        say(.told(session: id))
    }

    private static func film(_ task: URLSessionTask) -> String? {
        guard let parcel = task.taskDescription, parcel.hasSuffix("/" + Saved.film) else { return nil }
        return String(parcel.dropLast(Saved.film.count + 1))
    }

    private func say(_ news: News) {
        // In their order, and before the system hears that all is done.
        let tell = tell
        DispatchQueue.main.async { tell(news) }
    }
}
