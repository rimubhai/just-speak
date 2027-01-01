// Sends visitors to https: without it a browser gives no microphone. All else
// are files.
export default {
  fetch(request, env) {
    const url = new URL(request.url);
    if (url.protocol === "http:" && url.hostname === "bolo.ferdousmikdad.com") {
      url.protocol = "https:";
      return Response.redirect(url, 301);
    }
    return env.ASSETS.fetch(request);
  },
};
