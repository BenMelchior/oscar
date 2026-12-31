import Foundation

extension SessionModel {
    /// `oscar://add-server?url=…` (the QR code in the web app). An instance that already has
    /// an account here goes on screen; any other opens the login with the address filled in
    /// and checked. Nothing is signed in without the user's email and code.
    func addServer(fromLink address: String) async {
        // A cold-start link must not race the stored-session restore.
        await restore()
        guard let url = ServerURL.normalize(address) else { return }
        if let known = accountStore.account(forAddress: url) {
            if known.id != accountStore.activeAccountId || !isSignedIn {
                await switchTo(accountId: known.id)
            }
            return
        }
        guard isSignedIn else {
            // The root login, at its address step.
            leaveReauth()
            login.requestedServer = address
            return
        }
        // One sheet at a time: whatever is up goes first.
        let router = AppRouter.shared
        let wasCovered = router.settingsPresented || router.menuPresented
        router.settingsPresented = false
        router.menuPresented = false
        if wasCovered {
            try? await Task.sleep(for: .milliseconds(600))
        }
        beginLogin(reauth: nil)
        login.requestedServer = address
        addServerPresented = true
    }
}
