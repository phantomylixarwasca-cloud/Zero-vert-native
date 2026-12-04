package com.zerosievert.test;
import android.view.InputDevice;
import android.view.KeyEvent;
import com.yoyogames.runner.RunnerJNILib;
import java.lang.reflect.Field;
import java.util.HashSet;
final class NativeInput {
    private static Field state;
    private static final HashSet<Integer> pendingKeys=new HashSet<>(),pendingMouse=new HashSet<>();
    private static boolean processing(){
        try {if(state==null)state=Class.forName("com.company.game.DemoRenderer").getField("m_state");Object value=state.get(null);return value!=null&&"Process".equals(value.toString());}catch(Exception e){return false;}
    }
    static synchronized boolean ready(){
        if(!processing())return false;
        for(int code:pendingKeys)sendKey(code,false);pendingKeys.clear();
        for(int index:pendingMouse)RunnerJNILib.MouseButtonEvent(index,false);pendingMouse.clear();return true;
    }
    static synchronized void flushPending(){if(!pendingKeys.isEmpty()||!pendingMouse.isEmpty())ready();}
    private static void sendKey(int code,boolean down){KeyEvent e=new KeyEvent(down?KeyEvent.ACTION_DOWN:KeyEvent.ACTION_UP,code);RunnerJNILib.KeyEvent(e.getAction(),code,e.getUnicodeChar(),InputDevice.SOURCE_KEYBOARD,0);}
    static synchronized void key(int code,boolean down){if(ready())sendKey(code,down);else if(!down)pendingKeys.add(code);}
    static synchronized void move(float x,float y){if(ready())RunnerJNILib.MouseMoveEvent(x,y);}
    static synchronized void mouse(int index,boolean down){if(ready())RunnerJNILib.MouseButtonEvent(index,down);else if(!down)pendingMouse.add(index);}
}
