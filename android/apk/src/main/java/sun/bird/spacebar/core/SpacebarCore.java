package sun.bird.spacebar.core;

/** Loads the Rust core and exposes its JNI entry points. */
public final class SpacebarCore {
    static {
        System.loadLibrary("spacebar_core");
    }

    private SpacebarCore() {}

    /** Version and pinned endpoints of the Rust core, as one line. */
    public static native String version();
}
