//! Motor com o backend real do `cpal`, sem depender de placa de som (RF-AUD-*, RNF-WIN-13).
//! No container de CI não há áudio: o motor precisa abrir assim mesmo, avisar e seguir
//! com o relógio de reserva.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dubsim_audio::{AudioEngine, AudioError, EngineEvent, ParticipantId};

fn _assert_send_sync() {
    fn f<T: Send + Sync>() {}
    f::<AudioEngine>();
}

fn motor() -> (AudioEngine, Arc<Mutex<Vec<EngineEvent>>>) {
    let eventos = Arc::new(Mutex::new(Vec::new()));
    let e = eventos.clone();
    let m = AudioEngine::new(Arc::new(move |ev| e.lock().unwrap().push(ev)))
        .expect("o motor abre mesmo sem dispositivos");
    (m, eventos)
}

#[test]
fn rf_aud_01_motor_abre_e_toca_ate_o_fim_com_ou_sem_saida() {
    let (m, eventos) = motor();
    let _ = m.devices();
    m.load_mix(Arc::new(vec![0.0; 48_000 * 2]));
    m.play(0, Some(300));
    assert!(m.is_playing() || m.position_ms() >= 300);
    let t0 = Instant::now();
    while m.is_playing() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!m.is_playing(), "para sozinho em until_ms");
    assert_eq!(m.position_ms(), 300);
    std::thread::sleep(Duration::from_millis(100));
    let ev = eventos.lock().unwrap();
    assert!(
        ev.iter().any(|e| matches!(e, EngineEvent::Clock { .. })),
        "eventos de relógio"
    );
    assert!(ev.iter().any(|e| matches!(
        e,
        EngineEvent::Clock {
            position_ms: 300,
            playing: false
        }
    )));
    if !m.has_output() {
        assert!(
            ev.iter().any(|e| matches!(e, EngineEvent::Error(_))),
            "sem saída, play avisa"
        );
    }
}

#[test]
fn rf_dub_05_seek_e_pause_no_motor() {
    let (m, _) = motor();
    m.load_mix(Arc::new(vec![0.0; 48_000 * 2 * 10]));
    m.seek(2_000);
    assert_eq!(m.position_ms(), 2_000);
    m.play(4_000, None);
    std::thread::sleep(Duration::from_millis(150));
    m.pause();
    let p = m.position_ms();
    assert!(!m.is_playing());
    assert!((4_000..4_600).contains(&p), "{p}");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(m.position_ms(), p, "pausado não anda");
    m.set_latency_ms(42);
    assert_eq!(m.latency_ms(), 42);
}

#[test]
fn rf_aud_02_erros_de_microfone_sao_claros() {
    let (m, _) = motor();
    let p = ParticipantId::new("p1");
    match m.set_input(&p, Some("id-que-nao-existe")) {
        Err(AudioError::DispositivoNaoEncontrado(_)) => {}
        outro => panic!("esperado dispositivo não encontrado, veio {outro:?}"),
    }
    let dir = tempfile::tempdir().unwrap();
    match m.start_recording(&p, &dir.path().join("t.wav")) {
        Err(AudioError::SemEntrada(_)) => {}
        outro => panic!("esperado sem entrada, veio {outro:?}"),
    }
    assert!(matches!(
        m.stop_recording(&p),
        Err(AudioError::NaoGravando(_))
    ));
    assert!(m.set_output(Some("saida-que-nao-existe")).is_err());
    // volta para a saída padrão (pode não existir no CI)
    let _ = m.set_output(None);
}

#[test]
fn rf_loc_03_dois_participantes_gravam_ao_mesmo_tempo() {
    let (m, eventos) = motor();
    m.load_mix(Arc::new(vec![0.0; 48_000 * 2 * 10]));
    m.set_latency_ms(30);
    let a = ParticipantId::new("ana");
    let b = ParticipantId::new("bia");
    let ea = m.virtual_input(&a, 48_000).unwrap();
    let eb = m.virtual_input(&b, 44_100).unwrap();
    let dir = tempfile::tempdir().unwrap();
    m.play(1_000, None);
    std::thread::sleep(Duration::from_millis(50));
    let pos0 = m.position_ms();
    m.start_recording(&a, &dir.path().join("a.wav")).unwrap();
    m.start_recording(&b, &dir.path().join("b.wav")).unwrap();
    assert!(matches!(
        m.start_recording(&a, &dir.path().join("x.wav")),
        Err(AudioError::JaGravando(_))
    ));
    assert!(m.is_recording(&a) && m.is_recording(&b));
    // 400 ms de "voz" em blocos de 10 ms, no ritmo do relógio
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(10));
        ea.push(&[0.3; 480]);
        eb.push(&[0.2; 441]);
    }
    let ta = m.stop_recording(&a).unwrap();
    let tb = m.stop_recording(&b).unwrap();
    assert!(!m.is_recording(&a));
    for t in [&ta, &tb] {
        assert_eq!(t.sample_rate, 48_000);
        // posição no início − 30 ms de latência (com a folga do agendamento das threads)
        let esperado = pos0.saturating_sub(30);
        assert!(
            t.timeline_start_ms >= esperado && t.timeline_start_ms <= esperado + 200,
            "{} vs {esperado}",
            t.timeline_start_ms
        );
        assert!((200..=420).contains(&t.duration_ms), "{}", t.duration_ms);
        let audio = dubsim_audio::read_wav(&t.path).unwrap();
        assert_eq!((audio.sample_rate, audio.channels), (48_000, 1));
    }
    let va = dubsim_audio::read_wav(&ta.path).unwrap();
    let vb = dubsim_audio::read_wav(&tb.path).unwrap();
    assert!(va.samples.iter().all(|&x| (x - 0.3).abs() < 1e-3));
    assert!(vb.samples.iter().all(|&x| (x - 0.2).abs() < 1e-3));
    let ev = eventos.lock().unwrap();
    for p in [&a, &b] {
        assert!(
            ev.iter()
                .any(|e| matches!(e, EngineEvent::Level { participant, .. } if participant == p)),
            "nível de {p}"
        );
    }
    drop(ev);
    m.remove_input(&a).unwrap();
    assert!(matches!(
        m.start_recording(&a, &dir.path().join("y.wav")),
        Err(AudioError::SemEntrada(_))
    ));
}
