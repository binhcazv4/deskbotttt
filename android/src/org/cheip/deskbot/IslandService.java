package org.cheip.deskbot;

import android.os.Bundle;
import android.service.voice.VoiceInteractionSession;
import android.service.voice.VoiceInteractionSessionService;

/** The phone's own way to call its assistant (a long press, a swipe): DeskBot listens. */
public final class IslandService extends VoiceInteractionSessionService {
    @Override public VoiceInteractionSession onNewSession(Bundle args) {
        return new VoiceInteractionSession(this, Brain.MAIN) {
            @Override public void onPrepareShow(Bundle args, int flags) {
                // it has its own windows
                setUiEnabled(false);
            }

            @Override public void onShow(Bundle args, int flags) {
                super.onShow(args, flags);
                Native.line("@CALL");
                Brain.MAIN.post(this::finish);
            }
        };
    }
}
