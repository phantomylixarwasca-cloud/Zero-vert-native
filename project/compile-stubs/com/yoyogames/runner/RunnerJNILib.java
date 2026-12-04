package com.yoyogames.runner;
/** Compile only: never packaged. The template provides the native implementations. */
public final class RunnerJNILib {
    public static native void KeyEvent(int action,int key,int unicode,int source,int repeat);
    public static native void MouseMoveEvent(float x,float y);
    public static native void MouseButtonEvent(int button,boolean down);
}
