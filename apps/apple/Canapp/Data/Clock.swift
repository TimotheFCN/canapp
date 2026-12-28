import Foundation
import Synchronization

/// The time, for everything that is compared with a TV guide. In Unix seconds.
nonisolated enum Clock {
    /// How far this device's clock is behind the server's, in seconds.
    private static let behind = Mutex(0.0)

    /// Each answer of the server says what time it is there, to the second. Only a clock that is really wrong is
    /// corrected.
    static func serverSays(_ date: Date) {
        let difference = date.timeIntervalSince1970 + 0.5 - Date.now.timeIntervalSince1970
        behind.withLock { $0 = abs(difference) > 3 ? difference : 0 }
    }

    static var present: Double { Date.now.timeIntervalSince1970 + behind.withLock { $0 } }

    /// "Mon, 28 Dec 2026 01:32:47 GMT", as every server writes it.
    static func date(_ header: String) -> Date? {
        try? Date(header, strategy: style)
    }

    private static let style = Date.VerbatimFormatStyle(
        format: """
            \(weekday: .abbreviated), \(day: .twoDigits) \(month: .abbreviated) \(year: .defaultDigits) \
            \(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits):\
            \(second: .twoDigits) GMT
            """,
        locale: Locale(identifier: "en_US_POSIX"), timeZone: .gmt, calendar: Calendar(identifier: .gregorian)
    ).parseStrategy
}
