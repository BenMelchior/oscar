package lu.osc.oscar.data

import lu.osc.oscar.data.model.ServerAccount
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AccountStoreTest {
    private val prefs = FakeSharedPreferences()
    private val store = AccountStore { prefs }

    private fun account(
        id: String,
        url: String,
        instanceId: String = "11111111-1111-4111-8111-${id.padStart(12, '0')}",
        name: String = "Feuerwehr $id",
    ) = ServerAccount(
        id = id,
        baseUrl = url,
        instanceId = instanceId,
        instanceName = name,
        email = "user$id@example.org",
        userName = "User $id",
    )

    @Test
    fun `empty store has no active account`() {
        assertEquals(AccountsState(), store.state.value)
        assertNull(store.active)
        assertTrue(store.accounts.isEmpty())
    }

    @Test
    fun `upsert appends and setActive selects`() {
        val a = store.upsert(account("a", "https://a.example"))
        assertEquals("a", a.id)
        assertNull(store.active)
        store.setActive("a")
        assertEquals(a, store.active)
        store.upsert(account("b", "https://b.example"))
        assertEquals(listOf("a", "b"), store.accounts.map { it.id })
        assertEquals("a", store.state.value.activeId)
    }

    @Test
    fun `upsert by URL keeps the existing id and replaces the entry`() {
        store.upsert(account("a", "https://a.example"))
        store.setActive("a")
        val relogged = store.upsert(account("fresh", "https://a.example", name = "Umbenannt").copy(needsReauth = false))
        assertEquals("a", relogged.id)
        assertEquals("Umbenannt", relogged.instanceName)
        assertEquals(1, store.accounts.size)
        assertEquals("a", store.state.value.activeId)
        assertNotEquals("fresh", store.accounts.single().id)
    }

    @Test
    fun `removing the active account picks the next one, the last one picks the previous`() {
        store.upsert(account("a", "https://a.example"))
        store.upsert(account("b", "https://b.example"))
        store.upsert(account("c", "https://c.example"))
        store.setActive("b")
        store.remove("b")
        assertEquals("c", store.state.value.activeId)
        store.remove("c")
        assertEquals("a", store.state.value.activeId)
        store.remove("a")
        assertNull(store.state.value.activeId)
        assertTrue(store.accounts.isEmpty())
    }

    @Test
    fun `removing a background account leaves the active one`() {
        store.upsert(account("a", "https://a.example"))
        store.upsert(account("b", "https://b.example"))
        store.setActive("a")
        store.remove("b")
        assertEquals("a", store.state.value.activeId)
        store.remove("unknown")
        assertEquals(listOf("a"), store.accounts.map { it.id })
    }

    @Test
    fun `byInstance and byUrl find the entry`() {
        store.upsert(account("a", "https://a.example", instanceId = "4f0c1b2a-0000-4000-8000-000000000001"))
        store.upsert(account("b", "https://b.example", instanceId = "4f0c1b2a-0000-4000-8000-000000000002"))
        assertEquals("b", store.byInstance("4f0c1b2a-0000-4000-8000-000000000002")?.id)
        assertNull(store.byInstance("4f0c1b2a-0000-4000-8000-000000000009"))
        assertEquals("a", store.byUrl("https://a.example")?.id)
        assertNull(store.byUrl("https://a.example/"))
    }

    @Test
    fun `reauth flag round-trips`() {
        store.upsert(account("a", "https://a.example"))
        store.markNeedsReauth("a")
        assertTrue(store.byId("a")?.needsReauth == true)
        store.clearReauth("a")
        assertFalse(store.byId("a")?.needsReauth == true)
        store.markNeedsReauth("missing")
    }

    @Test
    fun `state is persisted as JSON and read back by a new store`() {
        store.upsert(account("a", "https://a.example"))
        store.upsert(account("b", "https://b.example"))
        store.setActive("b")
        store.markNeedsReauth("a")
        val json = prefs.getString(AccountStore.KEY_ACCOUNTS, null)
        assertTrue(json != null && json.contains("\"baseUrl\":\"https://a.example\""))
        assertEquals("b", prefs.getString(AccountStore.KEY_ACTIVE_ID, null))

        val reloaded = AccountStore { prefs }
        assertEquals(store.state.value, reloaded.state.value)
        assertTrue(reloaded.byId("a")?.needsReauth == true)
    }

    @Test
    fun `a stale active id falls back to the first account and garbage starts empty`() {
        prefs
            .edit()
            .putString(
                AccountStore.KEY_ACCOUNTS,
                "[{\"id\":\"a\",\"baseUrl\":\"https://a.example\",\"instanceId\":\"i\",\"instanceName\":\"A\",\"email\":\"e\",\"userName\":\"u\"}]",
            ).putString(AccountStore.KEY_ACTIVE_ID, "gone")
            .apply()
        assertEquals("a", AccountStore { prefs }.state.value.activeId)

        prefs.edit().putString(AccountStore.KEY_ACCOUNTS, "not json").apply()
        assertEquals(AccountsState(), AccountStore { prefs }.state.value)
    }

    @Test
    fun `an entry stored without a web address still loads and takes one later`() {
        prefs
            .edit()
            .putString(
                AccountStore.KEY_ACCOUNTS,
                """[{"id":"a","baseUrl":"https://api.a.example","instanceId":"i","instanceName":"Oscar",""" +
                    """"email":"a@example.org","userName":"Anna"}]""",
            ).apply()
        val loaded = AccountStore { prefs }
        assertNull(loaded.byId("a")?.webUrl)
        assertEquals("api.a.example", loaded.byId("a")?.host)

        loaded.setWebUrl("a", "https://a.example")
        val reloaded = AccountStore { prefs }.byId("a")
        assertEquals("https://a.example", reloaded?.webUrl)
        assertEquals("a.example", reloaded?.host)
    }

    @Test
    fun `an account is found by its web or its API address`() {
        val a = store.upsert(account("a", "https://api.a.example").copy(webUrl = "https://a.example"))
        assertEquals(a, store.byAddress("https://a.example"))
        assertEquals(a, store.byAddress("https://api.a.example"))
        assertNull(store.byAddress("https://b.example"))
    }

    @Test
    fun `moving the API keeps the entry and refuses an occupied address`() {
        store.upsert(account("a", "https://api.a.example").copy(webUrl = "https://a.example"))
        store.upsert(account("b", "https://api.b.example"))

        assertTrue(store.setBaseUrl("a", "https://api2.a.example"))
        assertEquals("https://api2.a.example", store.byId("a")?.baseUrl)
        assertEquals("https://a.example", store.byId("a")?.webUrl)

        assertFalse(store.setBaseUrl("a", "https://api.b.example"))
        assertFalse(store.setBaseUrl("missing", "https://api.c.example"))
        assertEquals("https://api2.a.example", store.byId("a")?.baseUrl)
    }
}
