import UIKit
import UserNotifications

/// APNs registration callbacks and notification taps. The delegate methods that the
/// system may call off the main actor are `nonisolated` and hop with a `Task`.
@MainActor
final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    /// Set by `OscarApp` before the scene exists, the way `AppRouter.shared` is reached: the
    /// delegate is created by the system and cannot be handed the session any other way.
    weak static var session: SessionModel?

    func application(
        _: UIApplication,
        didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        return true
    }

    func application(_: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        let hex = deviceToken.map { String(format: "%02x", $0) }.joined()
        Self.session?.pushRegistrar.deviceTokenReceived(hex)
    }

    func application(_: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: any Error) {
        Self.session?.pushRegistrar.registrationFailed(error)
    }

    nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter,
        willPresent _: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .sound, .list])
    }

    nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        let userInfo = PushRouting.stringValues(response.notification.request.content.userInfo)
        Task { @MainActor in
            await AppDelegate.session?.handle(push: userInfo)
        }
        completionHandler()
    }
}
