package app.localport.loader;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.zip.CRC32;
import static app.localport.loader.FilesIO.*;

/** Reapplies the port author's three buttons to a verified user-supplied menu. */
final class MobileProfiles {
    static final String MENU="zs_vanilla/ui/mm_sidebar_settings.ui";
    static final Content.Item INSTALLED=new Content.Item(10277,"9ce3674f806e094fc8b74f41f5ca138d28c3b60c590e7563c9d3a9622bf37053");
    private static String button(String label,String scale,String grass,boolean moving,boolean weather,boolean low) {
        String tab="\t\t\t\t\t", inner=tab+"\t",call=inner+"\t";
        String[] settings={"resolution scaling","amount grass","dynamic grass","fog rain","low spec"};
        String[] values={scale,grass,String.valueOf(moving),String.valueOf(weather),String.valueOf(low)};
        StringBuilder s=new StringBuilder(tab+"{\r\n"+inner+"name: \""+label+"\",\r\n"+inner+"setting: \"low spec\",\r\n"
                +inner+"force_button: true,\r\n"+inner+"callback: fn {\r\n"+call+"CallInherited()\r\n");
        for(int i=0;i<settings.length;i++)s.append(call).append("SettingsSet(\"").append(settings[i]).append("\", ").append(values[i]).append(")\r\n");
        return s+call+"PopUpMessage(\""+label+"\")\r\n"+inner+"}\r\n"+tab+"},\r\n";
    }
    static long apply(File f)throws IOException{
        byte[] src=Files.readAllBytes(f.toPath());check(src.length==9050,"Menú de rendimiento incompatible.");
        String buttons=button("M51 / X7b (60%)","0.60","0.15",false,false,true)
                +button("POCO F6 (80%)","0.80","0.35",false,true,true)
                +button("Base (100%)","1.00","0.60",true,true,false);
        ByteArrayOutputStream out=new ByteArrayOutputStream();out.write(src,0,3787);out.write(buttons.getBytes(StandardCharsets.UTF_8));
        out.write(src,3787,4122-3787);out.write("_scrollable".getBytes(StandardCharsets.UTF_8));out.write(src,4122,src.length-4122);
        byte[] installed=out.toByteArray();check(installed.length==INSTALLED.size && hex(sha().digest(installed)).equals(INSTALLED.sha),"El perfil gráfico reconstruido es incorrecto.");
        Files.write(f.toPath(),installed);CRC32 crc=new CRC32();crc.update(installed);return crc.getValue();
    }
}
