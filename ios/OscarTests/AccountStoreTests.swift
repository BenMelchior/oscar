@testable import Oscar
import XCTest

@MainActor
final class AccountStoreTests: XCTestCase {
    private var suiteName = ""
    private var defaults = UserDefaults.standard

    override func setUp() async throws {
        suiteName = "AccountStoreTests-\(UUID().uuidString)"
        defaults = try XCTUnwrap(UserDefaults(suiteName: suiteName))
    }

    override func tearDown() async throws {
        defaults.removePersistentDomain(forName: suiteName)
    }

    func testEmptyStoreHasNoActiveAccount() {
        let store = AccountStore(defaults: defaults)
        XCTAssertTrue(store.accounts.isEmpty)
        XCTAssertTrue(store.isEmpty)
        XCTAssertNil(store.activeAccount)
        XCTAssertNil(store.activeAccountId)
        XCTAssertTrue(store.otherAccounts.isEmpty)
    }

    func testFirstAccountBecomesActiveAndLaterOnesDoNot() {
        let store = AccountStore(defaults: defaults)
        let first = TestSupport.account("https://a.example")
        let second = TestSupport.account("https://b.example")
        store.upsert(first)
        XCTAssertEqual(store.activeAccountId, first.id)
        store.upsert(second)
        XCTAssertEqual(store.activeAccountId, first.id)
        XCTAssertEqual(store.otherAccounts, [second])

        store.setActive(id: second.id)
        XCTAssertEqual(store.activeAccount, second)
        store.setActive(id: UUID())
        XCTAssertEqual(store.activeAccount, second, "an unknown id is ignored")
    }

    func testUpsertByURLKeepsTheExistingId() {
        let store = AccountStore(defaults: defaults)
        let original = TestSupport.account("https://a.example", email: "old@example.org", needsReauth: true)
        store.upsert(original)
        let relogged = TestSupport.account("https://a.example", email: "new@example.org", userName: "Neu")
        let stored = store.upsert(relogged)

        XCTAssertEqual(store.accounts.count, 1)
        XCTAssertEqual(stored.id, original.id)
        XCTAssertEqual(stored.email, "new@example.org")
        XCTAssertEqual(stored.userName, "Neu")
        XCTAssertFalse(stored.needsReauth)
        XCTAssertEqual(store.account(forURL: TestSupport.url("https://a.example"))?.id, original.id)
    }

    func testRemovingTheActiveAccountPicksTheNext() {
        let store = AccountStore(defaults: defaults)
        let first = TestSupport.account("https://a.example")
        let second = TestSupport.account("https://b.example")
        store.upsert(first)
        store.upsert(second)

        store.remove(id: first.id)
        XCTAssertEqual(store.accounts, [second])
        XCTAssertEqual(store.activeAccountId, second.id)

        store.remove(id: second.id)
        XCTAssertTrue(store.accounts.isEmpty)
        XCTAssertNil(store.activeAccountId)
    }

    func testRemovingABackgroundAccountKeepsTheActiveOne() {
        let store = AccountStore(defaults: defaults)
        let first = TestSupport.account("https://a.example")
        let second = TestSupport.account("https://b.example")
        store.upsert(first)
        store.upsert(second)
        store.remove(id: second.id)
        XCTAssertEqual(store.activeAccountId, first.id)
        XCTAssertEqual(store.accounts, [first])
    }

    func testAccountForInstance() {
        let store = AccountStore(defaults: defaults)
        let instanceA = UUID()
        let instanceB = UUID()
        let first = TestSupport.account("https://a.example", instanceId: instanceA)
        let second = TestSupport.account("https://b.example", instanceId: instanceB)
        store.upsert(first)
        store.upsert(second)
        XCTAssertEqual(store.account(forInstance: instanceB)?.id, second.id)
        XCTAssertEqual(store.account(forInstance: instanceA)?.id, first.id)
        XCTAssertNil(store.account(forInstance: UUID()))
    }

    func testReauthFlagsAndEmail() {
        let store = AccountStore(defaults: defaults)
        let account = TestSupport.account("https://a.example")
        store.upsert(account)
        store.markNeedsReauth(id: account.id)
        XCTAssertEqual(store.account(id: account.id)?.needsReauth, true)
        store.clearReauth(id: account.id)
        XCTAssertEqual(store.account(id: account.id)?.needsReauth, false)
        store.setEmail("neu@example.org", id: account.id)
        XCTAssertEqual(store.account(id: account.id)?.email, "neu@example.org")
        // Unknown ids are ignored.
        store.markNeedsReauth(id: UUID())
        XCTAssertEqual(store.accounts.count, 1)
    }

    func testPersistenceRoundTrip() {
        let first = TestSupport.account("https://a.example:8443", name: "Feuerwehr A")
        let second = TestSupport.account("https://b.example", name: "Feuerwehr B", needsReauth: true)
        do {
            let store = AccountStore(defaults: defaults)
            store.upsert(first)
            store.upsert(second)
            store.setActive(id: second.id)
        }

        let reloaded = AccountStore(defaults: defaults)
        XCTAssertEqual(reloaded.accounts, [first, second])
        XCTAssertEqual(reloaded.activeAccountId, second.id)
        XCTAssertEqual(reloaded.activeAccount?.instanceName, "Feuerwehr B")
        XCTAssertEqual(reloaded.activeAccount?.needsReauth, true)
        XCTAssertEqual(reloaded.accounts.first?.hostLabel, "a.example:8443")
    }

    /// A stale active id (removed elsewhere) falls back to the first account instead of none.
    func testStaleActiveIdFallsBackToFirstAccount() {
        let first = TestSupport.account("https://a.example")
        do {
            let store = AccountStore(defaults: defaults)
            store.upsert(first)
        }
        defaults.set(UUID().uuidString, forKey: AccountStore.activeAccountKey)
        let reloaded = AccountStore(defaults: defaults)
        XCTAssertEqual(reloaded.activeAccountId, first.id)
    }

    // MARK: - File-backed store (the app's `onDevice()` form) and migration from UserDefaults

    private func makeFileURL() throws -> URL {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("AccountStoreTests-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: dir) }
        return dir.appendingPathComponent("accounts.json")
    }

    /// What an older app version left behind: the list and the active id in `UserDefaults`.
    private func seedLegacyDefaults(_ accounts: [ServerAccount], active: UUID?) throws {
        defaults.set(try JSONEncoder().encode(accounts), forKey: AccountStore.accountsKey)
        defaults.set(active?.uuidString, forKey: AccountStore.activeAccountKey)
    }

    func testMigratesLegacyDefaultsIntoFileAndClearsDefaults() throws {
        let file = try makeFileURL()
        let first = TestSupport.account("https://a.example")
        let second = TestSupport.account("https://b.example", needsReauth: true)
        try seedLegacyDefaults([first, second], active: second.id)

        let store = AccountStore(defaults: defaults, file: file)

        XCTAssertEqual(store.accounts, [first, second])
        XCTAssertEqual(store.activeAccountId, second.id)
        XCTAssertTrue(FileManager.default.fileExists(atPath: file.path))
        // The copy that backups would include is gone.
        XCTAssertNil(defaults.data(forKey: AccountStore.accountsKey))
        XCTAssertNil(defaults.string(forKey: AccountStore.activeAccountKey))
    }

    func testMigratedFileIsExcludedFromBackup() throws {
        let file = try makeFileURL()
        try seedLegacyDefaults([TestSupport.account("https://a.example")], active: nil)

        _ = AccountStore(defaults: defaults, file: file)

        let values = try file.resourceValues(forKeys: [.isExcludedFromBackupKey])
        XCTAssertEqual(values.isExcludedFromBackup, true)
    }

    func testFileTakesPrecedenceOverLegacyDefaultsAfterMigration() throws {
        let file = try makeFileURL()
        let migrated = TestSupport.account("https://a.example")
        try seedLegacyDefaults([migrated], active: migrated.id)
        _ = AccountStore(defaults: defaults, file: file)

        // A stale legacy entry (e.g. restored from an old backup) must not override the file.
        let stale = TestSupport.account("https://stale.example")
        try seedLegacyDefaults([stale], active: stale.id)
        let reloaded = AccountStore(defaults: defaults, file: file)

        XCTAssertEqual(reloaded.accounts, [migrated])
        XCTAssertEqual(reloaded.activeAccountId, migrated.id)
    }

    func testFileStoreRoundTripKeepsActiveAccountAndKeepsDefaultsEmpty() throws {
        let file = try makeFileURL()
        let first = TestSupport.account("https://a.example")
        let second = TestSupport.account("https://b.example")
        do {
            let store = AccountStore(defaults: defaults, file: file)
            store.upsert(first)
            store.upsert(second)
            store.setActive(id: second.id)
        }

        let reloaded = AccountStore(defaults: defaults, file: file)

        XCTAssertEqual(reloaded.accounts, [first, second])
        XCTAssertEqual(reloaded.activeAccountId, second.id)
        XCTAssertNil(defaults.data(forKey: AccountStore.accountsKey))
    }

    func testRemovingLastAccountEmptiesTheFileStore() throws {
        let file = try makeFileURL()
        let account = TestSupport.account("https://a.example")
        do {
            let store = AccountStore(defaults: defaults, file: file)
            store.upsert(account)
            store.remove(id: account.id)
        }

        let reloaded = AccountStore(defaults: defaults, file: file)

        XCTAssertTrue(reloaded.isEmpty)
        XCTAssertNil(reloaded.activeAccountId)
    }

    func testCorruptFileFallsBackToLegacyDefaults() throws {
        let file = try makeFileURL()
        try Data("not json".utf8).write(to: file)
        let account = TestSupport.account("https://a.example")
        try seedLegacyDefaults([account], active: account.id)

        let store = AccountStore(defaults: defaults, file: file)

        XCTAssertEqual(store.accounts, [account])
        // ...and the migration rewrites a valid file.
        let again = AccountStore(defaults: defaults, file: file)
        XCTAssertEqual(again.accounts, [account])
    }

    func testEmptyFileAndEmptyDefaultsStartEmptyWithoutWritingAFile() throws {
        let file = try makeFileURL()

        let store = AccountStore(defaults: defaults, file: file)

        XCTAssertTrue(store.isEmpty)
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
    }

    // MARK: - Web address

    func testAccountStoredWithoutWebAddressStillDecodes() throws {
        let id = UUID()
        let json = """
        [{"id":"\(id.uuidString)","baseURL":"https://api.a.example","instanceId":"\(UUID().uuidString)",
          "instanceName":"Oscar","userId":"u1","email":"a@example.org","userName":"Anna","needsReauth":false}]
        """
        defaults.set(Data(json.utf8), forKey: AccountStore.accountsKey)

        let store = AccountStore(defaults: defaults)

        let account = try XCTUnwrap(store.account(id: id))
        XCTAssertNil(account.webURL)
        XCTAssertEqual(account.hostLabel, "api.a.example")

        store.setWebURL(TestSupport.url("https://a.example"), id: id)
        let reloaded = try XCTUnwrap(AccountStore(defaults: defaults).account(id: id))
        XCTAssertEqual(reloaded.webURL, TestSupport.url("https://a.example"))
        XCTAssertEqual(reloaded.hostLabel, "a.example")
    }

    func testAccountIsFoundByWebOrApiAddress() {
        let store = AccountStore(defaults: defaults)
        let account = TestSupport.account("https://api.a.example", webURL: "https://a.example")
        store.upsert(account)

        XCTAssertEqual(store.account(forAddress: TestSupport.url("https://a.example")), account)
        XCTAssertEqual(store.account(forAddress: TestSupport.url("https://api.a.example")), account)
        XCTAssertNil(store.account(forAddress: TestSupport.url("https://b.example")))
    }

    func testReloginKeepsTheWebAddressItCarries() {
        let store = AccountStore(defaults: defaults)
        store.upsert(TestSupport.account("https://api.a.example", webURL: "https://a.example"))
        let stored = store.upsert(TestSupport.account("https://api.a.example", webURL: "https://a.example"))
        XCTAssertEqual(stored.webURL, TestSupport.url("https://a.example"))
        XCTAssertEqual(store.accounts.count, 1)
    }

    func testMovingTheApiKeepsTheEntryAndRefusesAnOccupiedAddress() {
        let store = AccountStore(defaults: defaults)
        let first = TestSupport.account("https://api.a.example", webURL: "https://a.example")
        let second = TestSupport.account("https://api.b.example")
        store.upsert(first)
        store.upsert(second)

        XCTAssertTrue(store.setBaseURL(TestSupport.url("https://api2.a.example"), id: first.id))
        XCTAssertEqual(store.account(id: first.id)?.baseURL, TestSupport.url("https://api2.a.example"))
        XCTAssertEqual(store.account(id: first.id)?.webURL, first.webURL)

        XCTAssertFalse(store.setBaseURL(TestSupport.url("https://api.b.example"), id: first.id))
        XCTAssertEqual(store.account(id: first.id)?.baseURL, TestSupport.url("https://api2.a.example"))
    }
}
