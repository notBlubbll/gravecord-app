package sun.bird.spacebar;

import android.app.Activity;
import android.os.Bundle;
import android.widget.TextView;

import sun.bird.spacebar.core.SpacebarCore;

public class MainActivity extends Activity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        TextView view = new TextView(this);
        view.setTextSize(16f);
        view.setPadding(48, 48, 48, 48);

        String text;
        try {
            text = SpacebarCore.version();
        } catch (Throwable t) {
            text = "Failed to load spacebar_core: " + t;
        }
        view.setText(text);

        setContentView(view);
    }
}
