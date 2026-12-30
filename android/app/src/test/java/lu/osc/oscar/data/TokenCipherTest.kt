package lu.osc.oscar.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import java.security.GeneralSecurityException
import java.util.Base64
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/**
 * The envelope logic of the Keystore cipher, with a plain JVM AES key standing in for
 * the Android Keystore (which unit tests cannot reach).
 */
class TokenCipherTest {
    private class JvmCipher(
        private val key: SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey(),
    ) : AesGcmTokenCipher() {
        override fun key(): SecretKey = key

        override fun encode(bytes: ByteArray): String = Base64.getEncoder().encodeToString(bytes)

        override fun decode(text: String): ByteArray = Base64.getDecoder().decode(text)
    }

    private val token = "eyJhbGciOi.refresh-token-value"

    @Test
    fun `sealed token opens to the original and hides the plaintext`() {
        val cipher = JvmCipher()
        val sealed = cipher.seal(token)
        assertFalse(sealed.contains("refresh-token"))
        assertEquals(token, cipher.open(sealed))
    }

    @Test
    fun `every seal uses a fresh IV`() {
        val cipher = JvmCipher()
        assertNotEquals(cipher.seal(token), cipher.seal(token))
    }

    @Test
    fun `tampered or foreign envelopes are rejected`() {
        val cipher = JvmCipher()
        val bytes = Base64.getDecoder().decode(cipher.seal(token))
        bytes[bytes.size - 1] = (bytes[bytes.size - 1].toInt() xor 1).toByte()
        val tampered = Base64.getEncoder().encodeToString(bytes)
        assertThrows(GeneralSecurityException::class.java) { cipher.open(tampered) }
        assertThrows(GeneralSecurityException::class.java) { JvmCipher().open(cipher.seal(token)) }
        assertThrows(IllegalArgumentException::class.java) {
            cipher.open(Base64.getEncoder().encodeToString(byteArrayOf(9, 9)))
        }
    }
}
