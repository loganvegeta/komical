use rodio::{OutputStream, Sink, source::Source};
use std::time::Duration;
use tokio::sync::mpsc;
use std::thread;

pub enum AudioEvent {
    PlayTabSound,
    PlayDownloadStart,
    PlayDownloadFinish,
    PlayAction,
    PlayError,
    PlayPageTurn,
    PlaySelect,
}

pub struct AudioSystem {
    tx: mpsc::Sender<AudioEvent>,
}

impl AudioSystem {
    pub fn new() -> Self {
        let (tx, mut rx) = mpsc::channel(32);
        
        thread::spawn(move || {
            // Initialize Rodio output stream
            if let Ok((_stream, stream_handle)) = OutputStream::try_default() {
                // Background music sink
                if let Ok(bgm_sink) = Sink::try_new(&stream_handle) {
                    bgm_sink.set_volume(0.2); // Low volume for BGM
                    
                    // Simple retro anime arpeggio generator
                    // A custom source that generates a retro arpeggio loop
                    // For simplicity, we just queue some beeps
                    // A real app would load an MP3, but here we synthesize to be fully portable
                    let mut bgm_loop = vec![];
                    for f in [523.25, 659.25, 783.99, 1046.50, 783.99, 659.25] {
                        let source = rodio::source::SineWave::new(f as f32)
                            .take_duration(Duration::from_millis(150))
                            .amplify(0.1);
                        bgm_loop.push(source);
                    }
                    
                    // Play initial BGM
                    for s in &bgm_loop {
                        bgm_sink.append(s.clone());
                    }
                    
                    // Sound effect sink
                    if let Ok(sfx_sink) = Sink::try_new(&stream_handle) {
                        sfx_sink.set_volume(0.5);
                        
                        // Event loop for playing SFX
                        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                        rt.block_on(async move {
                            while let Some(event) = rx.recv().await {
                                match event {
                                    AudioEvent::PlayTabSound => {
                                        // Soft wind chime
                                        let chime = rodio::source::SineWave::new(1318.0)
                                            .take_duration(Duration::from_millis(60))
                                            .amplify(0.15);
                                        sfx_sink.append(chime);
                                    }
                                    AudioEvent::PlayDownloadStart => {
                                        // Rising pentatonic — hopeful anime start
                                        let n1 = rodio::source::SineWave::new(523.0)
                                            .take_duration(Duration::from_millis(80)).amplify(0.15);
                                        let n2 = rodio::source::SineWave::new(659.0)
                                            .take_duration(Duration::from_millis(80)).amplify(0.15);
                                        let n3 = rodio::source::SineWave::new(784.0)
                                            .take_duration(Duration::from_millis(120)).amplify(0.15);
                                        sfx_sink.append(n1);
                                        sfx_sink.append(n2);
                                        sfx_sink.append(n3);
                                    }
                                    AudioEvent::PlayDownloadFinish => {
                                        // Triumphant anime sparkle arpeggio (C-E-G-C)
                                        let c = rodio::source::SineWave::new(1047.0).take_duration(Duration::from_millis(80)).amplify(0.12);
                                        let e = rodio::source::SineWave::new(1319.0).take_duration(Duration::from_millis(80)).amplify(0.12);
                                        let g = rodio::source::SineWave::new(1568.0).take_duration(Duration::from_millis(80)).amplify(0.12);
                                        let c2 = rodio::source::SineWave::new(2093.0).take_duration(Duration::from_millis(200)).amplify(0.12);
                                        sfx_sink.append(c);
                                        sfx_sink.append(e);
                                        sfx_sink.append(g);
                                        sfx_sink.append(c2);
                                    }
                                    AudioEvent::PlayAction => {
                                        // Cute double 'piko' chirp
                                        let p1 = rodio::source::SineWave::new(1400.0).take_duration(Duration::from_millis(30)).amplify(0.12);
                                        let gap = rodio::source::SineWave::new(0.0).take_duration(Duration::from_millis(40)).amplify(0.0);
                                        let p2 = rodio::source::SineWave::new(1760.0).take_duration(Duration::from_millis(40)).amplify(0.12);
                                        sfx_sink.append(p1);
                                        sfx_sink.append(gap);
                                        sfx_sink.append(p2);
                                    }
                                    AudioEvent::PlayError => {
                                        // Descending sad tone
                                        let sad1 = rodio::source::SineWave::new(440.0).take_duration(Duration::from_millis(150)).amplify(0.2);
                                        let sad2 = rodio::source::SineWave::new(330.0).take_duration(Duration::from_millis(200)).amplify(0.2);
                                        sfx_sink.append(sad1);
                                        sfx_sink.append(sad2);
                                    }
                                    AudioEvent::PlayPageTurn => {
                                        // Quick gentle 'fwish' — page flip
                                        let fwish = rodio::source::SineWave::new(880.0).take_duration(Duration::from_millis(25)).amplify(0.08);
                                        sfx_sink.append(fwish);
                                    }
                                    AudioEvent::PlaySelect => {
                                        // Cute anime 'pi-po' select
                                        let pi = rodio::source::SineWave::new(1568.0).take_duration(Duration::from_millis(30)).amplify(0.1);
                                        let po = rodio::source::SineWave::new(2093.0).take_duration(Duration::from_millis(40)).amplify(0.1);
                                        sfx_sink.append(pi);
                                        sfx_sink.append(po);
                                    }
                                }
                            }
                        });
                    }
                }
            }
        });

        Self { tx }
    }

    pub async fn play_tab_sound(&self) {
        let _ = self.tx.send(AudioEvent::PlayTabSound).await;
    }

    pub async fn play_download_start(&self) {
        let _ = self.tx.send(AudioEvent::PlayDownloadStart).await;
    }

    pub async fn play_download_finish(&self) {
        let _ = self.tx.send(AudioEvent::PlayDownloadFinish).await;
    }

    pub async fn play_action(&self) {
        let _ = self.tx.send(AudioEvent::PlayAction).await;
    }

    pub async fn play_error(&self) {
        let _ = self.tx.send(AudioEvent::PlayError).await;
    }

    pub async fn play_page_turn(&self) {
        let _ = self.tx.send(AudioEvent::PlayPageTurn).await;
    }

    pub async fn play_select(&self) {
        let _ = self.tx.send(AudioEvent::PlaySelect).await;
    }
}
