// Hands the answer of a sign-in to the page that asked, which checks its state, and forgets it.
const answer = location.search;
history.replaceState(null, "", location.pathname);
const channel = new BroadcastChannel("clavisxrd.oauth");
channel.postMessage(answer);
channel.close();
window.close();
