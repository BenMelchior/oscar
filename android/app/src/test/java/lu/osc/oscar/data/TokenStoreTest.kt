package lu.osc.oscar.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.GeneralSecurityException

/** Per-account keys of the sealed refresh tokens; the Keystore is replaced by a fake cipher. */
class TokenStoreTest {
    /** Reversible "encryption" that makes the stored value recognisable. */
    private class FakeCipher : TokenCipher {
        override fun seal(plain: String): String = "sealed(${plain.reversed()})"

        override fun open(sealed: String): String {
            if (!sealed.startsWith("sealed(") ||
                !sealed.endsWith(")")
            ) {
                throw GeneralSecurityException("foreign envelope")
            }
            return sealed.removePrefix("sealed(").removeSuffix(")").reversed()
        }
    }

    private val prefs = FakeSharedPreferences()
    private val store = TokenStore({ prefs }, FakeCipher())

    @Test
    fun `tokens are stored per account under their own keys`() {
        store.setRefreshToken("a", "token-a")
        store.setRefreshToken("b", "token-b")
        assertEquals("token-a", store.refreshToken("a"))
        assertEquals("token-b", store.refreshToken("b"))
        assertNull(store.refreshToken("c"))
        assertEquals("sealed(a-nekot)", prefs.getString("refresh_token:a", null))
        assertFalse(prefs.contains("refresh_token"))
    }

    @Test
    fun `clear removes one account and leaves the others`() {
        store.setRefreshToken("a", "token-a")
        store.setRefreshToken("b", "token-b")
        store.clear("a")
        assertNull(store.refreshToken("a"))
        assertEquals("token-b", store.refreshToken("b"))
        assertFalse(prefs.contains("refresh_token:a"))
        assertTrue(prefs.contains("refresh_token:b"))
    }

    @Test
    fun `deleteLegacy drops the single-session key only`() {
        prefs.edit().putString("refresh_token", "sealed(ycagel)").apply()
        store.setRefreshToken("a", "token-a")
        store.deleteLegacy()
        assertFalse(prefs.contains("refresh_token"))
        assertEquals("token-a", store.refreshToken("a"))
        // Idempotent.
        store.deleteLegacy()
        assertEquals("token-a", store.refreshToken("a"))
    }

    @Test
    fun `an unopenable token is dropped for that account only`() {
        prefs.edit().putString("refresh_token:a", "garbage").apply()
        store.setRefreshToken("b", "token-b")
        assertNull(store.refreshToken("a"))
        assertFalse(prefs.contains("refresh_token:a"))
        assertEquals("token-b", store.refreshToken("b"))
    }
}
