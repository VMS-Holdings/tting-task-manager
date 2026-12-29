-- batch_jobs.starter: 「비서 세팅」에서 켠 작업 (`brief` · `offers` · `saved` · `weekly`). 종류마다 하나다.
-- batch_jobs.skip_empty: 1 이면 알릴 것이 없다는 답에는 알리지 않는다.
ALTER TABLE batch_jobs ADD COLUMN starter TEXT;
ALTER TABLE batch_jobs ADD COLUMN skip_empty INTEGER NOT NULL DEFAULT 0;
CREATE UNIQUE INDEX batch_jobs_starter ON batch_jobs (starter) WHERE starter IS NOT NULL;
