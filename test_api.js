const data = await fetch('http://localhost:3001/api/auth/login', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ linkedin_id: 'jepson001' })
}).then(r => r.json());

const threads = await fetch('http://localhost:3001/api/rooms/general/threads', {
  headers: { 'Authorization': `Bearer ${data.token}` }
}).then(r => r.text());

console.log("THREADS:", threads);
