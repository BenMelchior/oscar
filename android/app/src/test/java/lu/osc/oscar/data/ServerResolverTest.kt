package lu.osc.oscar.data

import kotlinx.coroutines.test.runTest
import lu.osc.oscar.data.model.InstanceInfo
import lu.osc.oscar.data.model.ServerAccount
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.fail
import org.junit.Test

class ServerResolverTest {
    /** Fixed answers: discovery files by web origin, instance infos by API origin. */
    private class FakeNetwork(
        private val discovery: Map<String, ServerDiscovery> = emptyMap(),
        private val instances: Map<String, InstanceInfo> = emptyMap(),
    ) : ServerNetwork {
        override suspend fun discovery(webUrl: String): ServerDiscovery = discovery[webUrl] ?: ServerDiscovery.Absent

        override suspend fun instanceInfo(baseUrl: String): InstanceInfo =
            instances[baseUrl] ?: throw ApiException(404, ApiClient.NOT_AN_OSCAR_SERVER)
    }

    private fun resolver(
        discovery: Map<String, ServerDiscovery> = emptyMap(),
        instances: Map<String, InstanceInfo> = emptyMap(),
    ) = ServerResolver(FakeNetwork(discovery, instances)) { ServerUrl.normalize(it, allowCleartextLoopback = false) }

    private fun info(
        webUrl: String?,
        id: String = INSTANCE,
    ) = InstanceInfo(id = id, webUrl = webUrl, name = "CIS Nord")

    private val account =
        ServerAccount(
            id = "a",
            baseUrl = "https://api.oscar.example",
            instanceId = INSTANCE,
            instanceName = "CIS Nord",
            email = "a@example.org",
            userName = "Anna",
            webUrl = WEB,
        )

    private suspend fun assertNotConfirmed(resolver: ServerResolver) {
        try {
            resolver.resolve(WEB)
            fail("expected the address to be refused")
        } catch (e: ApiException) {
            assertEquals(ServerResolver.NOT_CONFIRMED, e.message)
        }
    }

    @Test
    fun `a web address resolves to the API that names it back`() =
        runTest {
            val server =
                resolver(
                    discovery = mapOf(WEB to ServerDiscovery.Found("https://api.oscar.example/")),
                    instances = mapOf("https://api.oscar.example" to info("https://oscar.example/")),
                ).resolve(WEB)
            assertEquals(WEB, server.webUrl)
            assertEquals("https://api.oscar.example", server.apiUrl)
            assertEquals(INSTANCE, server.info.id)
        }

    @Test
    fun `an empty apiUrl means the web origin`() =
        runTest {
            for (apiUrl in listOf(null, "", "  ")) {
                val server =
                    resolver(
                        discovery = mapOf(WEB to ServerDiscovery.Found(apiUrl)),
                        instances = mapOf(WEB to info(WEB)),
                    ).resolve(WEB)
                assertEquals(WEB, server.apiUrl)
                assertEquals(WEB, server.webUrl)
            }
        }

    @Test
    fun `an API naming another web app, none or an unusable one is refused`() =
        runTest {
            for (webUrl in listOf("https://other.example", null, "not a url")) {
                assertNotConfirmed(
                    resolver(
                        discovery = mapOf(WEB to ServerDiscovery.Found("https://api.oscar.example")),
                        instances = mapOf("https://api.oscar.example" to info(webUrl)),
                    ),
                )
            }
            assertNotConfirmed(resolver(discovery = mapOf(WEB to ServerDiscovery.Found("http://api.oscar.example"))))
        }

    @Test
    fun `without a discovery file the address is the API`() =
        runTest {
            val api = "https://api.oscar.example"
            val server = resolver(instances = mapOf(api to info("https://oscar.example/"))).resolve(api)
            assertEquals(api, server.apiUrl)
            assertEquals(WEB, server.webUrl)

            val old = resolver(instances = mapOf(api to info(null))).resolve(api)
            assertNull(old.webUrl)
        }

    @Test
    fun `neither a web app nor an API surfaces the API's error`() =
        runTest {
            try {
                resolver().resolve(WEB)
                fail("expected a 404")
            } catch (e: ApiException) {
                assertEquals(404, e.status)
            }
        }

    @Test
    fun `the same instance is followed to its new API`() =
        runTest {
            val moved =
                resolver(
                    discovery = mapOf(WEB to ServerDiscovery.Found("https://api2.oscar.example")),
                    instances = mapOf("https://api2.oscar.example" to info(WEB)),
                ).relocatedApi(account)
            assertEquals("https://api2.oscar.example", moved)
        }

    @Test
    fun `another instance or an unconfirmed API is not followed`() =
        runTest {
            val discovery = mapOf(WEB to ServerDiscovery.Found("https://api2.oscar.example"))
            val other = mapOf("https://api2.oscar.example" to info(WEB, id = "22222222-2222-4222-8222-222222222222"))
            val unconfirmed = mapOf("https://api2.oscar.example" to info("https://evil.example"))
            assertNull(resolver(discovery, other).relocatedApi(account))
            assertNull(resolver(discovery, unconfirmed).relocatedApi(account))
            assertNull(resolver(discovery).relocatedApi(account))
        }

    @Test
    fun `nothing to follow when unchanged, unreachable or without a web address`() =
        runTest {
            val unchanged =
                resolver(
                    discovery = mapOf(WEB to ServerDiscovery.Found("https://api.oscar.example")),
                    instances = mapOf("https://api.oscar.example" to info(WEB)),
                )
            assertNull(unchanged.relocatedApi(account))
            assertNull(resolver().relocatedApi(account))
            assertNull(unchanged.relocatedApi(account.copy(webUrl = null)))
        }

    private companion object {
        const val WEB = "https://oscar.example"
        const val INSTANCE = "11111111-1111-4111-8111-111111111111"
    }
}
