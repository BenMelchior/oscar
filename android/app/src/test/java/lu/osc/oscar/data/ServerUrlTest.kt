package lu.osc.oscar.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ServerUrlTest {
    private fun release(raw: String) = ServerUrl.normalize(raw, allowCleartextLoopback = false)

    private fun debug(raw: String) = ServerUrl.normalize(raw, allowCleartextLoopback = true)

    @Test
    fun `https origin passes through, trimmed, host lowercased, trailing slash dropped`() {
        assertEquals("https://oscar.example.com", release("https://oscar.example.com"))
        assertEquals("https://oscar.example.com", release("  https://Oscar.EXAMPLE.com/  "))
        assertEquals("https://oscar.example.com", release("HTTPS://oscar.example.com"))
        assertEquals("https://oscar.example.com:8443", release("https://oscar.example.com:8443/"))
    }

    @Test
    fun `default ports are dropped so one server has one spelling`() {
        assertEquals("https://oscar.example.com", release("https://oscar.example.com:443"))
        assertEquals("http://localhost", debug("http://localhost:80"))
        assertEquals("http://10.0.2.2:8080", debug("http://10.0.2.2:8080"))
    }

    @Test
    fun `http is only accepted for the loopback hosts in debug`() {
        assertEquals("http://localhost:8080", debug("http://localhost:8080"))
        assertEquals("http://127.0.0.1:8081", debug("http://127.0.0.1:8081"))
        assertEquals("http://10.0.2.2:8082", debug("http://10.0.2.2:8082"))
        assertNull(debug("http://oscar.example.com"))
        assertNull(debug("http://192.168.1.10:8080"))
        assertNull(release("http://localhost:8080"))
        assertNull(release("http://10.0.2.2:8080"))
        assertNull(release("http://oscar.example.com"))
    }

    @Test
    fun `paths, queries, fragments and credentials are rejected`() {
        assertNull(release("https://oscar.example.com/oscar"))
        assertNull(release("https://oscar.example.com/api"))
        assertNull(release("https://oscar.example.com/?x=1"))
        assertNull(release("https://oscar.example.com?x=1"))
        assertNull(release("https://oscar.example.com#top"))
        assertNull(release("https://user:pw@oscar.example.com"))
        assertNull(release("https://user@oscar.example.com"))
    }

    @Test
    fun `an address without a scheme is https`() {
        assertEquals("https://oscar.example.com", release("oscar.example.com"))
        assertEquals("https://oscar.example.com:8443", release(" Oscar.Example.com:8443/ "))
        assertNull(release("oscar.example.com/login"))
        assertNull(release("user@oscar.example.com"))
        // A loopback host without a scheme is the local backend where cleartext is allowed.
        assertEquals("http://10.0.2.2:8080", debug("10.0.2.2:8080"))
        assertEquals("http://localhost:5173", debug("localhost:5173"))
        assertEquals("https://localhost:5173", release("localhost:5173"))
        assertEquals("https://oscar.example.com", debug("oscar.example.com"))
    }

    @Test
    fun `other schemes and garbage are rejected`() {
        assertNull(release(""))
        assertNull(release("   "))
        assertNull(release("oscar example.com"))
        assertNull(release("ftp://oscar.example.com"))
        assertNull(release("oscar://verify?token=x"))
        assertNull(release("https://"))
        assertNull(release("https:///path"))
        assertNull(release("https://oscar example.com"))
        assertNull(release("mailto:ben@example.org"))
    }
}
