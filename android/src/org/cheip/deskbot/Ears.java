package org.cheip.deskbot;

import android.content.Intent;
import android.os.RemoteException;
import android.speech.RecognitionService;
import android.speech.SpeechRecognizer;

/** Only a name for the system: DeskBot hears by itself. */
public final class Ears extends RecognitionService {
    @Override protected void onStartListening(Intent i, Callback c) {
        try {
            c.error(SpeechRecognizer.ERROR_CLIENT);
        } catch (RemoteException e) {
            // the caller is gone
        }
    }

    @Override protected void onCancel(Callback c) {}

    @Override protected void onStopListening(Callback c) {}
}
