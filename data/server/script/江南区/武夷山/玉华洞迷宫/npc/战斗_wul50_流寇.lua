-- 武夷山玉华洞迷宫 战斗NPC 流寇01（五毒50级任务）
-- byÊºDan_Deng(2003-08-05)

function OnDeath()
	UTask_wu = GetTask(10)
	if (UTask_wu == 50*256+10) then
		SetTask(10,50*256+20)
		AddNote("Lại đi lên núi La Tiêu để đánh bại bọn cường đạo, lấy lại Ngọc San Hô ")
		Msg2Player("Bắt được tên đầu lĩnh, mới biết được là Ngọc San Hô đã bị bọn cường đạo Vũ Di sơn cướp đi, chúng và bọn cướp ở La Tiêu có quan hệ với nhau ")
	end
end;
