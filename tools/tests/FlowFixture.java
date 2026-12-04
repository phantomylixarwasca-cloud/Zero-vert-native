package app.localport.loader;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;

public final class FlowFixture {
    interface Checked {void run()throws Exception;}
    static void reject(Checked action)throws Exception{
        try {action.run();}catch(IOException expected){return;}throw new AssertionError("Invalid input was accepted.");
    }
    public static void main(String[] args)throws Exception{
        File root=new File(args[0]),src=new File(root,"base"),out=new File(root,"target");Files.write(src.toPath(),new byte[]{20,30,40});
        byte[] delta={(byte)214,(byte)195,(byte)196,0,0,1,3,0,14,4,0,1,6,2,60,19,1,1,1,19,2,0,1};
        Delta.apply(src,new ByteArrayInputStream(delta),out,4);
        if(!Arrays.equals(Files.readAllBytes(out.toPath()),new byte[]{20,60,30,40}))throw new AssertionError();
        for(int n=0;n<delta.length;n++){byte[] broken=Arrays.copyOf(delta,n);reject(()->Delta.apply(src,new ByteArrayInputStream(broken),out,4));}
        for(String bad:new String[]{"a/../b","/a","a\\b","a//b","a/./b","C:/data.win"})reject(()->FilesIO.path(bad));
        Source source=new Source();source.put("Folder/sound.ogg",()->null);reject(()->source.put("folder/SOUND.ogg",()->null));
        File pointer=new File(root,"current");FilesIO.write(pointer,"old");Content catalog=new Content(new ByteArrayInputStream(new byte[0]));
        File stage=FilesIO.directory(new File(root,"stage"));source.put("data.win",()->new ByteArrayInputStream(new byte[12]));
        reject(()->{catalog.install(source,stage,new ByteArrayInputStream(delta),s->{});FilesIO.write(pointer,"new");});
        if(!FilesIO.read(pointer).equals("old"))throw new AssertionError("Previous version changed");
        File instance=FilesIO.directory(new File(root,"instance"));File savePointer=new File(instance,"save-current");String slot=FilesIO.id();
        FilesIO.write(savePointer,slot);File saves=FilesIO.directory(new File(new File(instance,"saves"),slot));FilesIO.write(new File(saves,"slot1.sav"),"checkpoint");
        File archive=new File(root,"save.zip");try(OutputStream dest=new FileOutputStream(archive)){SaveArchive.export(saves,dest);}
        FilesIO.write(new File(saves,"slot1.sav"),"other");SaveArchive.restore(instance,archive);
        File restored=new File(new File(instance,"saves"),FilesIO.read(savePointer));if(!FilesIO.read(new File(restored,"slot1.sav")).equals("checkpoint"))throw new AssertionError();
        String before=FilesIO.read(savePointer);
        try(ZipOutputStream zip=new ZipOutputStream(new FileOutputStream(archive))){
            zip.putNextEntry(new ZipEntry("../outside.sav"));zip.write(1);zip.closeEntry();
        }
        reject(()->SaveArchive.restore(instance,archive));if(!before.equals(FilesIO.read(savePointer)))throw new AssertionError("Failed restore altered saves");
        byte[] known={7,11,13,17,19,23,29,31};CRC32 crc=new CRC32();crc.update(known);
        try(ZipOutputStream zip=new ZipOutputStream(new FileOutputStream(archive))){
            ZipEntry e=new ZipEntry("slot.sav");e.setMethod(ZipEntry.STORED);e.setSize(known.length);e.setCrc(crc.getValue());
            zip.putNextEntry(e);zip.write(known);zip.closeEntry();
        }
        byte[] corrupt=Files.readAllBytes(archive.toPath());
        for(int k=0;k+known.length<=corrupt.length;k++)if(Arrays.equals(Arrays.copyOfRange(corrupt,k,k+known.length),known)){corrupt[k]^=1;break;}
        Files.write(archive.toPath(),corrupt);reject(()->SaveArchive.restore(instance,archive));
        if(!before.equals(FilesIO.read(savePointer)))throw new AssertionError("CRC failure altered saves");
        System.out.println("Save export, restore, CRC rejection and rollback passed.");
        System.out.println("Synthetic patch, truncation, path, collision, and version rejection checks passed.");
    }
}
