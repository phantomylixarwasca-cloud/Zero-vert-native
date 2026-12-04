package com.zerosievert.test;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Color;
import android.os.Bundle;
import android.view.View;
import android.widget.*;
public final class LauncherActivity extends Activity {
    protected void onCreate(Bundle state){
        super.onCreate(state);Diagnostics.start(this);
        ScrollView scroll=new ScrollView(this);LinearLayout content=new LinearLayout(this);content.setOrientation(LinearLayout.VERTICAL);
        int padding=(int)(24*getResources().getDisplayMetrics().density);content.setPadding(padding,padding,padding,padding);content.setBackgroundColor(Color.rgb(17,22,25));scroll.addView(content);
        label(content,"ZERO SIEVERT",30,Color.WHITE);
        label(content,"Android · prueba experimental 0.2",17,Color.rgb(244,180,88));
        label(content,"Controles editables, doble joystick y utilidades de archivos. El juego usa los datos integrados al compilar.",16,Color.LTGRAY);
        button(content,"Jugar",new View.OnClickListener(){public void onClick(View v){Diagnostics.played=true;Intent intent=new Intent();intent.setClassName(LauncherActivity.this,"com.company.game.RunnerActivity");startActivity(intent);}});
        button(content,"Ajustes de controles y rendimiento",v->Settings.show(this,null));
        button(content,"Importar ZIP del juego (almacenar)",v->pick(10,false,"game.zip"));
        button(content,"Exportar ZIP importado",v->pick(11,true,"game.zip"));
        button(content,"Exportar copia de seguridad",v->pick(12,true,"zero-sievert-backup.zip"));
        button(content,"Restaurar copia de seguridad",v->new AlertDialog.Builder(this).setTitle("Restaurar archivos").setMessage("Cierra el juego antes de restaurar. Se reemplazarán archivos coincidentes. Exporta una copia actual primero.").setPositiveButton("Continuar",(d,w)->pick(13,false,"backup.zip")).setNegativeButton("Cancelar",null).show());
        button(content,"Controles y ayuda",new View.OnClickListener(){public void onClick(View v){help();}});
        button(content,"Compartir registro",new View.OnClickListener(){public void onClick(View v){Diagnostics.share(LauncherActivity.this);}});
        label(content,"Si el juego se cierra, vuelve a abrir esta app y comparte el registro para revisar el error.",15,Color.LTGRAY);
        setContentView(scroll);
    }
    private void pick(int code,boolean create,String name){Intent intent=new Intent(create?Intent.ACTION_CREATE_DOCUMENT:Intent.ACTION_OPEN_DOCUMENT);intent.addCategory(Intent.CATEGORY_OPENABLE);intent.setType(create?"application/zip":"*/*");if(create)intent.putExtra(Intent.EXTRA_TITLE,name);startActivityForResult(intent,code);}
    protected void onActivityResult(int code,int result,Intent data){super.onActivityResult(code,result,data);if(result!=RESULT_OK||data==null||data.getData()==null)return;final android.net.Uri uri=data.getData();switch(code){case 10:ArchiveTools.run(this,()->ArchiveTools.stageGame(this,uri));break;case 11:ArchiveTools.run(this,()->ArchiveTools.exportStaged(this,uri));break;case 12:ArchiveTools.run(this,()->ArchiveTools.backup(this,uri));break;case 13:ArchiveTools.run(this,()->ArchiveTools.restore(this,uri));break;}}
    private void label(LinearLayout layout,String text,int size,int color){TextView v=new TextView(this);v.setText(text);v.setTextSize(size);v.setTextColor(color);v.setPadding(0,8,0,18);layout.addView(v);}
    private void button(LinearLayout layout,String text,View.OnClickListener action){Button v=new Button(this);v.setText(text);v.setAllCaps(false);v.setOnClickListener(action);layout.addView(v);}
    private void help(){new AlertDialog.Builder(this).setTitle("Cómo probar")
        .setMessage("Empieza en MENÚ y cambia a JUEGO al entrar en una partida. Joystick izquierdo: movimiento WASD. Joystick derecho: dirección de apuntado hacia el cursor; también puedes tocar el escenario. Disparo y Mira envían los botones del ratón.\n\nTab y Esc alternan el modo por estimación; no leen el estado real del inventario. Editar permite arrastrar controles, cambiar su tamaño con + / - y restablecer cada perfil. Ajustes ofrece sensibilidad, opacidad y preferencias de pantalla.\n\nLos ZIP importados se almacenan para reconstrucción; no se cargan dinámicamente. Las copias guardan archivos privados accesibles, pendientes de confirmar las rutas reales de partidas.")
        .setPositiveButton("Entendido",null).show();}
}
