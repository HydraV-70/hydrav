<div align="center">
  <img src="assets/logo-256.png" width="128" alt="Hydrav">
  <h1>Hydrav</h1>
  <p><b>Programming that reads like instructions.</b><br>
  English syntax · Rust engine · reach into Rust, Python and JavaScript libraries</p>
</div>

```text
let(name) ask text(What is your name? )
show text(Hello ) joined with let(name)

repeat with let(i) from numb(1) to numb(5)
    if so let(i) remainder of numb(2) is equal to numb(0)
        show text(even ) joined with call convert.text(let(i))
    end if
end repeat