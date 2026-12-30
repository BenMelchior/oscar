package lu.osc.oscar.domain

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CalDavSetupTest {
    @Test
    fun `https server becomes caldavs without a port`() {
        assertEquals("caldavs://oscar.example.lu/dav/", CalDavSetup.davx5Uri("https://oscar.example.lu/dav/", true))
    }

    @Test
    fun `plain http keeps the port and uses caldav`() {
        assertEquals("caldav://10.0.2.2:8081/dav/", CalDavSetup.davx5Uri("http://10.0.2.2:8081/dav/", false))
    }

    @Test
    fun `missing path falls back to dav root`() {
        assertEquals("caldavs://oscar.example.lu/dav/", CalDavSetup.davx5Uri("https://oscar.example.lu", true))
    }

    @Test
    fun `unusable server url gives null`() {
        assertNull(CalDavSetup.davx5Uri("not a url", true))
        assertNull(CalDavSetup.davx5Uri("/dav/", true))
    }

    @Test
    fun `default device name is the trimmed model`() {
        assertEquals("Pixel 8", CalDavSetup.defaultDeviceName(" Pixel 8 "))
        assertEquals("Android", CalDavSetup.defaultDeviceName(""))
        assertEquals("Android", CalDavSetup.defaultDeviceName(null))
        assertEquals(100, CalDavSetup.defaultDeviceName("x".repeat(150)).length)
    }
}
