package org.bydlo.preview

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.graphics.drawable.Icon
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

/**
 * Brings the VPN interface for the engine and keeps the process in the foreground (ADR-0012,
 * ADR-0016). The window, the notification and Android only end the engine; the service closes
 * the interface and stops itself when the engine no longer runs.
 */
class TunnelService : VpnService() {
    // Everything below runs on this one thread, in order.
    private val worker = ThreadPoolExecutor(1, 1, 5, TimeUnit.SECONDS, LinkedBlockingQueue())
        .apply { allowCoreThreadTimeOut(true) }
    private var tunnel: ParcelFileDescriptor? = null
    // Android stops the service only if no newer start has arrived.
    private var start = 0

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            CONNECT -> {
                try {
                    startForeground(NOTIFICATION, notification(R.string.vpn_connecting))
                } catch (e: RuntimeException) {
                    // The consent was withdrawn in between.
                    worker.execute {
                        Native.end(Native.INTERFACE)
                        finish(startId)
                    }
                    return START_NOT_STICKY
                }
                worker.execute { connect(startId) }
            }
            DISCONNECT -> worker.execute {
                Native.end(Native.USER)
                finish(startId)
            }
            else -> worker.execute { finish(startId) }
        }
        return START_NOT_STICKY
    }

    // The user or another VPN app took the VPN away.
    override fun onRevoke() {
        worker.execute { Native.end(Native.USER) }
    }

    override fun onDestroy() {
        worker.execute { if (tunnel != null) Native.end(Native.USER) }
        super.onDestroy()
    }

    private fun connect(startId: Int) {
        // The engine of an older interface has already stopped, otherwise begin() returns null.
        val settings = Native.begin() ?: return finish(startId)
        close()
        val tun = try {
            establish(settings)
        } catch (e: android.content.pm.PackageManager.NameNotFoundException) {
            // Never silently change the user’s routing policy for a missing package.
            null
        } catch (e: RuntimeException) {
            null
        }
        if (tun == null) {
            Native.end(Native.INTERFACE)
            return finish(startId)
        }
        tunnel = tun
        if (!Native.run(tun.fd)) {
            close()
            return finish(startId)
        }
        start = startId
        getSystemService(NotificationManager::class.java)
            .notify(NOTIFICATION, notification(R.string.vpn_connected))
        Thread({
            Native.watch()
            worker.execute {
                if (tunnel === tun) {
                    close()
                    finish(start)
                }
            }
        }, "bydlo-watch").start()
    }

    /** Stops the service unless an interface is up or a newer start waits. */
    private fun finish(startId: Int) {
        start = startId
        if (tunnel == null) stopSelf(startId)
    }

    private fun close() {
        try {
            tunnel?.close()
        } catch (e: java.io.IOException) {
            // Nothing is left to release.
        }
        tunnel = null
    }

    private fun establish(settings: String): ParcelFileDescriptor? {
        val builder = Builder()
            .setSession("BYDLO")
            .setConfigureIntent(window())
            // The engine's own connections must not return into the tunnel.
            .addDisallowedApplication(packageName)
        if (Build.VERSION.SDK_INT >= 29) builder.setMetered(false)
        for (line in settings.lines()) {
            val part = line.split(' ')
            when (part[0]) {
                "exclude" -> if (part[1] != packageName) builder.addDisallowedApplication(part[1])
                "mtu" -> builder.setMtu(part[1].toInt())
                "address" -> builder.addAddress(part[1], part[2].toInt())
                "dns" -> builder.addDnsServer(part[1])
                "route" -> builder.addRoute(part[1], part[2].toInt())
            }
        }
        return builder.establish()
    }

    private fun window(): PendingIntent = PendingIntent.getActivity(
        this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
    )

    private fun notification(state: Int): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.vpn_channel), NotificationManager.IMPORTANCE_LOW),
        )
        val stop = PendingIntent.getService(
            this, 0, Intent(this, TunnelService::class.java).setAction(DISCONNECT), PendingIntent.FLAG_IMMUTABLE,
        )
        val icon = Icon.createWithResource(this, R.drawable.ic_vpn)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(icon)
            .setContentTitle("BYDLO")
            .setContentText(getString(state))
            .setContentIntent(window())
            .setOngoing(true)
            .addAction(Notification.Action.Builder(icon, getString(R.string.vpn_disconnect), stop).build())
            .build()
    }

    companion object {
        const val CONNECT = "org.bydlo.CONNECT"
        private const val DISCONNECT = "org.bydlo.DISCONNECT"
        private const val CHANNEL = "vpn"
        private const val NOTIFICATION = 1
    }
}
