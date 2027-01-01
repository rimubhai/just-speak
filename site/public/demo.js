// The computer on the page: the key is pressed, Bolo hears and writes, and the
// key is pressed again. As in the app, some words come at a time.
{
  const screen = document.getElementById("screen"), says = document.getElementById("says");
  const keys = screen.querySelector(".keys"), name = screen.querySelector("[data-app]");
  const buttons = [...document.getElementById("scenes").children];
  const NAMES = { notes: "Notes", chat: "Messages", email: "Mail" };
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let turn = 0;       // which showing it is: an older one stops
  let seen = false;
  let resume;         // goes on when the screen is seen again

  const place = scene => screen.querySelector(`[data-for=${scene}] .typed`);

  async function wait(time, mine) {
    await new Promise(done => setTimeout(done, time));
    if (!seen && mine === turn) await new Promise(done => { resume = done; });
    if (mine !== turn) throw "over";
  }

  async function press(mine) {
    keys.classList.add("pressed");
    await wait(260, mine);
    keys.classList.remove("pressed");
  }

  function choose(scene) {
    screen.dataset.scene = scene;
    screen.dataset.step = "rest";
    keys.classList.remove("pressed");
    name.textContent = NAMES[scene];
    for (const one of buttons) one.setAttribute("aria-pressed", one.dataset.scene === scene);
    return place(scene);
  }

  async function play(scene) {
    const mine = ++turn;
    resume?.();
    const typed = choose(scene);
    if (calm) {
      typed.textContent = typed.dataset.say;
      says.textContent = "Press once, speak, press again";
      return;
    }
    typed.replaceChildren();
    says.textContent = "Press once";
    try {
      await wait(1100, mine);
      await press(mine);
      screen.dataset.step = "hears";
      says.textContent = "Speak";
      await wait(1000, mine);
      const words = typed.dataset.say.split(" ");
      while (words.length) {
        const some = document.createElement("span");
        some.textContent = words.splice(0, 1 + Math.floor(Math.random() * 3)).join(" ") + " ";
        typed.append(some);
        await wait(330 + 130 * Math.random() + 120 * some.textContent.split(" ").length, mine);
      }
      await wait(300, mine);
      says.textContent = "Press again";
      await wait(450, mine);
      await press(mine);
      screen.dataset.step = "rest";
      says.textContent = "Written";
      await wait(2600, mine);
      const next = buttons[(buttons.findIndex(one => one.dataset.scene === scene) + 1) % buttons.length];
      play(next.dataset.scene);
    } catch (why) {
      if (why !== "over") throw why;
    }
  }

  for (const button of buttons) button.onclick = () => play(button.dataset.scene);
  new IntersectionObserver(([one]) => {
    seen = one.isIntersecting;
    if (seen && !turn) play("notes");
    else if (seen) resume?.();
  }, { threshold: .25 }).observe(screen);
}
