package androidx.core.content;
import android.content.Context;import android.net.Uri;import java.io.File;
/** Compile only: never packaged. */
public class FileProvider {
    public static Uri getUriForFile(Context c,String authority,File f){throw new UnsupportedOperationException();}
}
