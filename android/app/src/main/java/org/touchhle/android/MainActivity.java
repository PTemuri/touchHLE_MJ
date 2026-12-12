/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Parts of this file are derived from SDL 2's Android project template, which
 * has a different license. Please see vendor/SDL/LICENSE.txt for details.
 */
package org.touchhle.android;

import android.content.Context;
import android.content.Intent;
import android.net.wifi.WifiManager;

import org.libsdl.app.SDLActivity;

import java.io.File;
import java.util.ArrayList;

/**
 * A wrapper class over SDLActivity
 */

public class MainActivity extends SDLActivity {
    /** File name of an app in touchHLE_apps to start without the app picker. */
    public static final String EXTRA_APP = "app";
    /** touchHLE options for this run, separated by spaces. */
    public static final String EXTRA_OPTIONS = "options";

    private WifiManager.MulticastLock nearbyLock;

    /**
     * Called by touchHLE while a game looks for other devices on the local
     * network: without the lock, some devices drop the broadcasts it uses.
     */
    public void setNearbyDiscovery(boolean on) {
        if (on && nearbyLock == null) {
            WifiManager wifi = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            if (wifi != null) {
                nearbyLock = wifi.createMulticastLock("touchHLE nearby play");
                nearbyLock.setReferenceCounted(false);
                nearbyLock.acquire();
            }
        } else if (!on && nearbyLock != null) {
            nearbyLock.release();
            nearbyLock = null;
        }
    }

    /** Called by touchHLE when the app shares text: opens the share sheet. */
    public void shareText(final String subject, final String text) {
        runOnUiThread(() -> {
            Intent send = new Intent(Intent.ACTION_SEND);
            send.setType("text/plain");
            send.putExtra(Intent.EXTRA_TEXT, text);
            if (!subject.isEmpty()) {
                send.putExtra(Intent.EXTRA_SUBJECT, subject);
            }
            startActivity(Intent.createChooser(send, null));
        });
    }

    @Override
    protected String[] getLibraries() {
        return new String[]{
            "SDL2",
            "touchHLE"
        };
    }

    @Override
    protected String[] getArguments() {
        Intent intent = getIntent();
        String app = intent == null ? null : intent.getStringExtra(EXTRA_APP);
        if (app == null || app.isEmpty() || app.contains("/") || app.startsWith(".")) {
            return new String[0];
        }
        ArrayList<String> arguments = new ArrayList<>();
        File apps = new File(getExternalFilesDir(null), "touchHLE_apps");
        arguments.add(new File(apps, app).getPath());
        String options = intent.getStringExtra(EXTRA_OPTIONS);
        if (options != null) {
            for (String option : options.trim().split("\\s+")) {
                if (option.startsWith("--")) {
                    arguments.add(option);
                }
            }
        }
        return arguments.toArray(new String[0]);
    }
}
