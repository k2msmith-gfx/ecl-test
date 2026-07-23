//! Minimal Rust + ECL embedding experiment.
//!
//! Boots ECL, evaluates a few Lisp forms, runs benchmarks, then starts a
//! Slynk server so you can connect from Emacs/SLY with M-x sly-connect.

#![allow(non_upper_case_globals, non_camel_case_types, non_snake_case)]

use std::ffi::CString;
use std::io::Write;
use std::os::raw::c_char;
use std::time::Instant;

include!(concat!(env!("OUT_DIR"), "/ecl_bindings.rs"));

fn eval(lisp: &str) -> cl_object {
    let form = CString::new(lisp).unwrap();
    let cl_str = unsafe {
        ecl_make_simple_base_string(form.as_ptr(), lisp.len() as _)
    };
    let obj = unsafe { cl_read_from_string(1, cl_str) };
    unsafe { cl_eval(obj) }
}

fn bench(label: &str, iters: u32, f: impl Fn()) {
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    let per_iter_us = elapsed.as_secs_f64() * 1_000_000.0 / iters as f64;
    println!("{label}: {iters} iters in {elapsed:.2?}  ({per_iter_us:.2} µs/call)");
}

fn read_form(lisp: &str) -> cl_object {
    let form = CString::new(lisp).unwrap();
    let cl_str = unsafe { ecl_make_simple_base_string(form.as_ptr(), lisp.len() as _) };
    unsafe { cl_read_from_string(1, cl_str) }
}

fn main() {
    let prog = CString::new("ecl-test").unwrap();
    let mut argv: Vec<*mut c_char> = vec![prog.as_ptr() as *mut c_char, std::ptr::null_mut()];
    unsafe { cl_boot(1, argv.as_mut_ptr()) };

    println!("ECL booted\n");

    // Smoke test
    let tests = [
        "(+ 1 2 3)",
        "(mapcar #'1+ '(10 20 30))",
        "(defun factorial (n) (if (<= n 1) 1 (* n (factorial (- n 1)))))",
        "(factorial 10)",
        r#"(format nil "Hello from ECL embedded in Rust!")"#,
    ];

    for expr in &tests {
        print!("{expr}  =>  ");
        std::io::stdout().flush().unwrap();
        let result = eval(expr);
        unsafe { cl_print(1, result) };
        println!();
    }

    println!("\n--- benchmarks: parse+eval ---");

    eval("(defun factorial (n) (declare (type fixnum n) (optimize (speed 3) (safety 0) (debug 0))) (if (<= n 1) 1 (* n (factorial (- n 1)))))");

    bench("(+ 1 2)         parse+eval", 10_000, || { eval("(+ 1 2)"); });
    bench("(factorial 20)  parse+eval", 10_000, || { eval("(factorial 20)"); });

    eval("(defun sum-to (n) (declare (type fixnum n) (optimize (speed 3) (safety 0) (debug 0))) (let ((acc 0)) (dotimes (i n acc) (setq acc (+ acc i)))))");
    bench("(sum-to 1000)   parse+eval", 1_000,  || { eval("(sum-to 1000)"); });

    println!("\n--- benchmarks: eval-only (pre-parsed form) ---");

    // Compile functions to native code first.
    eval("(compile 'factorial)");
    eval("(compile 'sum-to)");

    let add_form      = read_form("(+ 1 2)");
    let fac_form      = read_form("(factorial 20)");
    let sum_form      = read_form("(sum-to 1000)");

    bench("(+ 1 2)         eval-only", 10_000, || { unsafe { cl_eval(add_form); } });
    bench("(factorial 20)  eval-only", 10_000, || { unsafe { cl_eval(fac_form); } });
    bench("(sum-to 1000)   eval-only", 1_000,  || { unsafe { cl_eval(sum_form); } });

    println!("\n--- benchmarks: cl_funcall on compiled function ---");

    // Realistic texture function: sine-based UV pattern.
    eval("(defun tex (u v) (declare (type single-float u v) (optimize (speed 3) (safety 0) (debug 0))) (the single-float (* 0.5 (+ 1.0 (sin (+ (* u 6.28318530718) (* v 3.14159265359)))))))");
    eval("(compile 'tex)");

    // Get the compiled function object directly from the symbol.
    let tex_sym = read_form("tex");
    let tex_fn  = unsafe { cl_symbol_function(tex_sym) };

    // Pre-box single-float arguments so argument prep is outside the timed loop.
    let u = unsafe { ecl_make_single_float(0.5_f32) };
    let v = unsafe { ecl_make_single_float(0.3_f32) };

    // Three paths: worst → best.
    bench("tex(u,v)  parse+eval ", 10_000,  || { eval("(tex 0.5 0.3)"); });
    let tex_form = read_form("(tex 0.5 0.3)");
    bench("tex(u,v)  eval-only  ", 10_000,  || { unsafe { cl_eval(tex_form); } });
    // narg counts the function itself: (funcall tex u v) = 3 total
    bench("tex(u,v)  cl_funcall ", 100_000, || { unsafe { cl_funcall(3, tex_fn, u, v); } });

    println!("\n--- benchmarks: dot_cos(a, b) ---");

    eval("(defun dot-cos (ax ay az bx by bz) (declare (type single-float ax ay az bx by bz) (optimize (speed 3) (safety 0) (debug 0))) (the single-float (cos (+ (* ax bx) (* ay by) (* az bz)))))");
    eval("(compile 'dot-cos)");

    let dc_sym = read_form("dot-cos");
    let dc_fn  = unsafe { cl_symbol_function(dc_sym) };

    let ax = unsafe { ecl_make_single_float(0.6_f32) };
    let ay = unsafe { ecl_make_single_float(0.8_f32) };
    let az = unsafe { ecl_make_single_float(0.0_f32) };
    let bx = unsafe { ecl_make_single_float(0.8_f32) };
    let by = unsafe { ecl_make_single_float(0.6_f32) };
    let bz = unsafe { ecl_make_single_float(0.0_f32) };

    bench("dot-cos  parse+eval  ", 10_000,  || { eval("(dot-cos 0.6 0.8 0.0 0.8 0.6 0.0)"); });
    let dc_form = read_form("(dot-cos 0.6 0.8 0.0 0.8 0.6 0.0)");
    bench("dot-cos  eval-only   ", 10_000,  || { unsafe { cl_eval(dc_form); } });
    bench("dot-cos  cl_funcall  ", 100_000, || { unsafe { cl_funcall(7, dc_fn, ax, ay, az, bx, by, bz); } });

    println!("\n--- starting Slynk server on port 4005 ---");

    // slynk-loader.lisp auto-detects the Lisp implementation and loads
    // the right backend. We use the copy that ships with Doom's SLY install.
    let slynk_loader = concat!(
        env!("HOME"),
        "/.config/emacs/.local/straight/repos/sly/slynk/slynk-loader.lisp"
    );
    if !std::path::Path::new(slynk_loader).exists() {
        println!("Slynk loader not found at {slynk_loader}");
        println!("Install SLY in Doom Emacs (`doom sync`) to enable the REPL server.");
        unsafe { cl_shutdown() };
        return;
    }
    eval(&format!(r#"(load "{slynk_loader}")"#));

    // Silently skip contribs that fail to compile (e.g. sly-quicklisp needs
    // Quicklisp, sly-asdf needs ASDF — neither is present in embedded ECL).
    eval(r#"
(setf *debugger-hook*
  (lambda (condition hook)
    (declare (ignore hook))
    (if (and (typep condition 'simple-error)
             (search "COMPILE-FILE returned NIL"
                     (format nil "~A" condition)))
        (let ((continue (find-restart 'continue condition)))
          (when continue (invoke-restart continue)))
        (let ((*debugger-hook* nil))
          (invoke-debugger condition)))))
"#);

    // Auto-continue past any COMPILE-FILE failures (contribs that need
    // Quicklisp/ASDF which aren't present in embedded ECL).
    eval(r#"
(setf *debugger-hook*
  (lambda (condition hook)
    (declare (ignore hook))
    (if (and (typep condition 'simple-error)
             (search "COMPILE-FILE returned NIL"
                     (format nil "~A" condition)))
        (let ((continue (find-restart 'continue condition)))
          (when continue (invoke-restart continue)))
        (let ((*debugger-hook* nil))
          (invoke-debugger condition)))))
"#);

    eval(r#"(slynk-loader:init :load-contribs nil)"#);

    eval(r#"(setf *debugger-hook* nil)"#);

    eval(r#"(slynk:create-server :port 4005 :dont-close t)"#);

    println!("Slynk listening on port 4005 — connect with M-x sly-connect in Emacs");
    println!("Press Enter to shut down.");
    let mut input = String::new();
    std::io::stdin().read_line(&mut input).unwrap();

    unsafe { cl_shutdown() };
}
