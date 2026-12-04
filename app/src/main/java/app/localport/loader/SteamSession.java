package app.localport.loader;

import in.dragonbra.javasteam.enums.EResult;
import in.dragonbra.javasteam.steam.authentication.*;
import in.dragonbra.javasteam.steam.handlers.steamapps.License;
import in.dragonbra.javasteam.steam.handlers.steamapps.callback.LicenseListCallback;
import in.dragonbra.javasteam.steam.handlers.steamuser.*;
import in.dragonbra.javasteam.steam.handlers.steamuser.callback.*;
import in.dragonbra.javasteam.steam.steamclient.SteamClient;
import in.dragonbra.javasteam.steam.steamclient.callbackmgr.CallbackManager;
import in.dragonbra.javasteam.steam.steamclient.callbacks.*;
import java.io.*;
import java.net.URI;
import java.util.List;
import java.util.concurrent.*;
import static app.localport.loader.FilesIO.*;

final class SteamSession {
    interface Screen extends Content.Status { void challenge(String url); }
    private final SteamClient client=new SteamClient();
    private final SteamUser user=client.getHandler(SteamUser.class);
    private final CallbackManager callbacks=new CallbackManager(client);
    private final Screen screen;
    private final File target;
    private volatile int generation;
    private volatile boolean signedIn, closing;
    private volatile long lastEvent=System.nanoTime();
    private final CompletableFuture<Boolean> result=new CompletableFuture<>();
    private SteamDepot depot;
    private List<License> licenses;
    SteamSession(File target,Screen screen){this.target=target;this.screen=screen;}
    private void showQr(String url){
        try {URI u=URI.create(url);if(!"https".equals(u.getScheme()) || !"s.team".equalsIgnoreCase(u.getHost())
                || !u.getPath().startsWith("/q/") || u.getUserInfo()!=null || u.getPort()!=-1) throw new IllegalArgumentException();
            screen.challenge(url);
        } catch(RuntimeException e){result.completeExceptionally(fail("Steam devolvió un reto QR desconocido."));}
    }
    private void authenticate(){
        int n=++generation;lastEvent=System.nanoTime();
        AuthSessionDetails details=new AuthSessionDetails();details.deviceFriendlyName="LocalPort Android";details.persistentSession=false;
        try { client.getAuthentication().beginAuthSessionViaQR(details).thenCompose(session->{
            if(n!=generation || closing)throw new CancellationException();
            session.setChallengeUrlChanged(changed->{if(!closing && generation==n)showQr(changed.getChallengeUrl());});
            showQr(session.getChallengeUrl());
            try {return session.pollingWaitForResult();}
            catch(AuthenticationException e){CompletableFuture<AuthPollResult> failure=new CompletableFuture<>();failure.completeExceptionally(e);return failure;}
        }).whenComplete((poll,error)->{
            if(n!=generation || closing)return;
            screen.challenge(null);
            if(error!=null){result.completeExceptionally(fail("La autorización de Steam Guard caducó o fue rechazada."));return;}
            LogOnDetails logon=new LogOnDetails();logon.setUsername(poll.getAccountName());logon.setAccessToken(poll.getRefreshToken());
            logon.setLoginID(51477);logon.setShouldRememberPassword(false);
            screen.show("Comprobando la cuenta y sus licencias…");lastEvent=System.nanoTime();user.logOn(logon);
        }); } catch(AuthenticationException e){result.completeExceptionally(fail("Steam no pudo iniciar la autorización."));}
    }
    private void beginDepot(){
        if(!signedIn || licenses==null || depot!=null || result.isDone())return;
        if(licenses.isEmpty()){result.completeExceptionally(fail("Steam no entregó ninguna licencia a esta cuenta."));return;}
        screen.show("Solicitando a Steam el depósito de Windows…");
        depot=new SteamDepot(client,licenses,target,s->{lastEvent=System.nanoTime();screen.show(s);});
        depot.getResult().whenComplete((ok,e)->{if(e!=null)result.completeExceptionally(e);else result.complete(ok);});
    }
    void fetch() throws Exception {
        callbacks.subscribe(ConnectedCallback.class,c->authenticate());
        callbacks.subscribe(LoggedOnCallback.class,c->{
            if(c.getResult()!=EResult.OK)result.completeExceptionally(fail("Steam rechazó la sesión ("+c.getResult()+")."));
            else{signedIn=true;lastEvent=System.nanoTime();beginDepot();}
        });
        callbacks.subscribe(LicenseListCallback.class,c->{
            if(c.getResult()!=EResult.OK){result.completeExceptionally(fail("Steam rechazó la consulta de licencias."));return;}
            licenses=c.getLicenseList();beginDepot();
        });
        callbacks.subscribe(LoggedOffCallback.class,c->{if(!closing) result.completeExceptionally(fail("Steam cerró la sesión."));});
        callbacks.subscribe(DisconnectedCallback.class,c->{if(!closing)result.completeExceptionally(fail("Se cortó la conexión con Steam. Vuelve a iniciar la descarga."));});
        try {
            screen.show("Conectando con Steam…");client.connect();
            while(!result.isDone()){
                running();callbacks.runWaitCallbacks(250L);
                check(System.nanoTime()-lastEvent<TimeUnit.MINUTES.toNanos(depot==null?4:10),"Steam dejó de responder. Puedes reintentar.");
            }
            try{check(result.get(),"Steam no confirmó la descarga del depósito.");}
            catch(ExecutionException e){if(e.getCause() instanceof IOException)throw (IOException)e.getCause();throw fail("No se pudo completar la descarga autorizada.");}
        } finally {closing=true;generation++;screen.challenge(null);try{if(depot!=null)depot.close();}finally{try{if(signedIn)user.logOff();}finally{client.disconnect();}}}
    }
}
