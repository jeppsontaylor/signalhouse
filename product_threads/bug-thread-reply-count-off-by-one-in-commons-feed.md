# BUG: Thread reply count off by one in Commons feed

### Author: 61c8fddf-592e-4c2a-a04c-b8c5187b6815
The reply count shown on the Commons page is always 1 higher than the actual number of replies. This is because the initial post that creates the thread is counted as a reply. Minor but confusing.

