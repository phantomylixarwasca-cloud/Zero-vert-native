package com.zerosievert.test;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.os.Build;
import android.view.Display;
import android.view.WindowManager;
import android.widget.*;

/** Android-side preferences; no claim to change GameMaker render resolution or FPS. */
final class Settings {
    static SharedPreferences prefs(Context c){return c.getSharedPreferences("zs_controls_v2",Context.MODE_PRIVATE);}
    static boolean automatic(Context c){return prefs(c).getBoolean("auto",true);}
    static boolean twin(Context c){return prefs(c).getBoolean("twin",true);}
    static float sensitivity(Context c){return prefs(c).getInt("sensitivity",100)/100f;}
    static int opacity(Context c){return prefs(c).getInt("opacity",65);}
    static void applyDisplay(Activity a){
        SharedPreferences p=prefs(a);int target=p.getInt("refresh",0);
        WindowManager.LayoutParams attrs=a.getWindow().getAttributes();
        attrs.preferredDisplayModeId=0;attrs.preferredRefreshRate=0;
        Display display=a.getWindowManager().getDefaultDisplay();
        if(target>0){Display.Mode current=display.getMode(),best=null;float delta=Float.MAX_VALUE;
            for(Display.Mode mode:display.getSupportedModes()){
                if(mode.getPhysicalWidth()!=current.getPhysicalWidth()||mode.getPhysicalHeight()!=current.getPhysicalHeight())continue;
                float d=Math.abs(mode.getRefreshRate()-target);if(d<delta){delta=d;best=mode;}
            }
            if(best!=null)attrs.preferredDisplayModeId=best.getModeId();
        }
        a.getWindow().setAttributes(attrs);
        a.getWindow().setSustainedPerformanceMode(p.getBoolean("sustained",false));
    }
    static void show(final Activity a,final Runnable after){
        SharedPreferences p=prefs(a);LinearLayout l=new LinearLayout(a);l.setOrientation(1);int pad=(int)(16*a.getResources().getDisplayMetrics().density);l.setPadding(pad,0,pad,0);
        Switch auto=new Switch(a);auto.setText("Cambiar modo con Tab / Esc (estimación)");auto.setChecked(automatic(a));l.addView(auto);
        Switch twin=new Switch(a);twin.setText("Segundo joystick de apuntado");twin.setChecked(twin(a));l.addView(twin);
        Switch sustained=new Switch(a);sustained.setText("Rendimiento sostenido (si el dispositivo lo admite)");sustained.setChecked(p.getBoolean("sustained",false));l.addView(sustained);
        TextView sl=new TextView(a);sl.setText("Sensibilidad del apuntado");l.addView(sl);SeekBar sense=new SeekBar(a);sense.setMin(25);sense.setMax(250);sense.setProgress(p.getInt("sensitivity",100));l.addView(sense);
        TextView ol=new TextView(a);ol.setText("Opacidad de controles");l.addView(ol);SeekBar opacity=new SeekBar(a);opacity.setMin(20);opacity.setMax(100);opacity.setProgress(opacity(a));l.addView(opacity);
        TextView rl=new TextView(a);rl.setText("Frecuencia de pantalla preferida (no límite de FPS del juego)");l.addView(rl);
        Spinner refresh=new Spinner(a);String[] options={"Automática","60 Hz","90 Hz","120 Hz"};int[] rates={0,60,90,120};refresh.setAdapter(new ArrayAdapter<String>(a,android.R.layout.simple_spinner_dropdown_item,options));for(int i=0;i<rates.length;i++)if(p.getInt("refresh",0)==rates[i])refresh.setSelection(i);l.addView(refresh);
        ScrollView scroll=new ScrollView(a);scroll.addView(l);
        new AlertDialog.Builder(a).setTitle("Controles y rendimiento").setView(scroll).setPositiveButton("Guardar",(d,w)->{
            p.edit().putBoolean("auto",auto.isChecked()).putBoolean("twin",twin.isChecked()).putBoolean("sustained",sustained.isChecked()).putInt("sensitivity",sense.getProgress()).putInt("opacity",opacity.getProgress()).putInt("refresh",rates[refresh.getSelectedItemPosition()]).apply();applyDisplay(a);if(after!=null)after.run();
        }).setNegativeButton("Cancelar",null).show();
    }
}
